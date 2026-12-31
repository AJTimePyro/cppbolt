//! Textual preprocessing: conditionals, object/function macros, and include resolution.
//!
//! See the mdBook guide at `docs/book/internals/preprocessor.md`.

mod condition;
mod directives;
mod include;
mod lines;
mod macros;
mod multiline;

use self::lines::splice_continuations;
use self::macros::MacroDef;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::CompileError;
use crate::source::{IncludeOrigin, IncludeProvider, NoIncludes};

static EMBEDDED_ONLY: NoIncludes = NoIncludes;

/// The source location of one preprocessed output line.
#[derive(Clone, Debug)]
pub struct Origin {
    pub file: String,
    pub line: usize,
}

pub(super) struct SourceLine {
    text: String,
    file: String,
    line: usize,
}

/// The state of one preprocessing run: the file being read, the conditional
/// nesting and the lines produced so far.
pub(super) struct LineState<'a> {
    /// The name of the file being read.
    pub(super) file: &'a str,
    /// The file the current one was included from, if any.
    pub(super) current_file: Option<&'a str>,
    /// Offset applied to physical line numbers by `#line`.
    pub(super) line_delta: i64,
    /// The `#if`/`#ifdef`/`#ifndef` nesting levels.
    pub(super) if_stack: Vec<Conditional>,
    /// The lines produced so far.
    pub(super) output_lines: Vec<SourceLine>,
}

impl LineState<'_> {
    pub(super) fn effective_line(&self, physical_line: usize) -> usize {
        (physical_line as i64)
            .saturating_add(self.line_delta)
            .max(1) as usize
    }
}

/// State for one `#if`/`#ifdef`/`#ifndef` nesting level.
pub(super) struct Conditional {
    parent_active: bool,
    taken: bool,
    active: bool,
    seen_else: bool,
}

impl SourceLine {
    pub(super) fn empty(file: &str, line: usize) -> Self {
        Self {
            text: String::new(),
            file: file.to_string(),
            line,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PreprocessedSource {
    pub text: String,
    origins: Vec<Origin>,
}

impl PreprocessedSource {
    pub fn origin(&self, line: usize) -> Option<&Origin> {
        self.origins.get(line.checked_sub(1)?)
    }
}

impl PreprocessedSource {
    pub fn map_error(&self, error: CompileError) -> CompileError {
        let col = error.col;
        match self.origin(error.line) {
            Some(origin) => error.at(origin.file.clone(), origin.line, col),
            None => error,
        }
    }
}

pub struct Preprocessor<'a> {
    macros: HashMap<String, MacroDef>,
    pragma_once_headers: HashSet<String>,
    includes: &'a dyn IncludeProvider,
    include_stack: Vec<(String, Option<IncludeOrigin>)>,
    virtual_file: Option<String>,
    current_line: usize,
    depth: crate::depth::DepthCounter,
}

impl Preprocessor<'static> {
    pub fn new() -> Self {
        Self::new_with_includes(&EMBEDDED_ONLY)
    }
}

impl<'a> Preprocessor<'a> {
    pub fn new_with_includes(includes: &'a dyn IncludeProvider) -> Self {
        let mut macros = HashMap::default();
        macros.insert(
            "__cplusplus".to_string(),
            MacroDef::Object("201703L".to_string()),
        );
        macros.insert(
            "__CPP_WASM__".to_string(),
            MacroDef::Object("1".to_string()),
        );
        Self {
            macros,
            pragma_once_headers: HashSet::default(),
            includes,
            include_stack: Vec::new(),
            virtual_file: None,
            current_line: 1,
            depth: crate::depth::DepthCounter::new(crate::depth::MAX_PREPROCESSOR_DEPTH),
        }
    }

    pub fn process(&mut self, input: &str) -> Result<String, CompileError> {
        Ok(self.process_named(input, "<input>")?.text)
    }

    pub fn process_named(
        &mut self,
        input: &str,
        root_file: &str,
    ) -> Result<PreprocessedSource, CompileError> {
        self.include_stack.push((root_file.to_string(), None));
        let result = self.process_lines(input, Some(root_file));
        self.include_stack.pop();
        let lines = result?;
        let text = lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let origins = lines
            .into_iter()
            .map(|line| Origin {
                file: line.file,
                line: line.line,
            })
            .collect();
        Ok(PreprocessedSource { text, origins })
    }

    /// Preprocesses the logical lines of one file.
    fn process_lines(
        &mut self,
        input: &str,
        current_file: Option<&str>,
    ) -> Result<Vec<SourceLine>, CompileError> {
        let file = current_file.unwrap_or("<input>");
        let mut state = LineState {
            file,
            current_file,
            line_delta: 0,
            if_stack: Vec::new(),
            output_lines: Vec::new(),
        };
        let prev_virtual_file = self.virtual_file.take();
        let (logical_lines, physical_lines) = splice_continuations(input);
        let result = self.process_logical_lines(logical_lines, &mut state);
        self.virtual_file = prev_virtual_file;
        result?;

        if !state.if_stack.is_empty() {
            return Err(CompileError::new(
                "Unterminated #if/#ifdef/#ifndef block at EOF",
                physical_lines.max(1),
                1,
            )
            .at(file, physical_lines.max(1), 1));
        }

        Ok(state.output_lines)
    }

    fn handle_conditional(
        &mut self,
        directive: &str,
        argument: &str,
        if_stack: &mut Vec<Conditional>,
        line_number: usize,
    ) -> Result<bool, CompileError> {
        match directive {
            "if" | "ifdef" | "ifndef" => {
                let parent_active = if_stack.last().map(|cond| cond.active).unwrap_or(true);
                let condition = match directive {
                    "if" => {
                        if parent_active {
                            self.evaluate_condition(argument, line_number)?
                        } else {
                            false
                        }
                    }
                    "ifdef" => self.has_macro(argument.trim()),
                    _ => !self.has_macro(argument.trim()),
                };
                if_stack.push(Conditional {
                    parent_active,
                    taken: condition,
                    active: parent_active && condition,
                    seen_else: false,
                });
                Ok(true)
            }
            "elif" => {
                let Some(previous) = if_stack.last() else {
                    return Err(CompileError::new("#elif without #if", line_number, 1));
                };
                if previous.seen_else {
                    return Err(CompileError::new("#elif after #else", line_number, 1));
                }
                let parent_active = previous.parent_active;
                let already_taken = previous.taken;
                let condition = if parent_active && !already_taken {
                    self.evaluate_condition(argument, line_number)?
                } else {
                    false
                };
                let Some(current) = if_stack.last_mut() else {
                    return Err(CompileError::new("#elif without #if", line_number, 1));
                };
                current.active = parent_active && !already_taken && condition;
                current.taken = already_taken || condition;
                Ok(true)
            }
            "else" => {
                let Some(current) = if_stack.last_mut() else {
                    return Err(CompileError::new("#else without #if", line_number, 1));
                };
                if current.seen_else {
                    return Err(CompileError::new("#else after #else", line_number, 1));
                }
                current.active = current.parent_active && !current.taken;
                current.taken = true;
                current.seen_else = true;
                Ok(true)
            }
            "endif" => {
                if if_stack.pop().is_none() {
                    return Err(CompileError::new("#endif without #if", line_number, 1));
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub(in crate::preprocessor) fn current_include_origin(&self) -> Option<IncludeOrigin> {
        self.include_stack.last().and_then(|(_, origin)| *origin)
    }

    pub(in crate::preprocessor) fn current_file(&self) -> &str {
        self.virtual_file.as_deref().unwrap_or_else(|| {
            self.include_stack
                .last()
                .map(|(name, _)| name.as_str())
                .unwrap_or("<input>")
        })
    }

    pub(in crate::preprocessor) fn has_macro(&self, name: &str) -> bool {
        self.macros.contains_key(name) || macros::is_predefined_location_macro(name)
    }

    /// The include-guard macro of a header: a leading `#ifndef NAME` immediately
    /// followed by `#define NAME` that encloses the remainder of the file.
    fn header_guard(content: &str) -> Option<String> {
        let mut lines = content.lines().map(str::trim);
        let guard = loop {
            let line = lines.next()?;
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            break line.strip_prefix("#ifndef").map(str::trim)?;
        };
        if guard.is_empty() || guard.contains(char::is_whitespace) {
            return None;
        }
        let mut saw_define = false;
        let mut depth = 1usize;
        for line in lines {
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            if !saw_define {
                if let Some(dir) = line.strip_prefix('#').map(str::trim_start)
                    && lines::split_directive(dir) == ("define", guard)
                {
                    saw_define = true;
                    continue;
                }
                return None;
            }
            if depth == 0 {
                return None;
            }
            if let Some(dir) = line.strip_prefix('#').map(str::trim_start) {
                let (kw, _) = lines::split_directive(dir);
                if matches!(kw, "if" | "ifdef" | "ifndef") {
                    depth += 1;
                } else if kw == "endif" {
                    depth -= 1;
                } else if depth == 1 && matches!(kw, "else" | "elif") {
                    return None;
                }
            }
        }
        (saw_define && depth == 0).then(|| guard.to_string())
    }

    fn handle_include(
        &mut self,
        header_spec: &str,
        current_file: Option<&str>,
        line_number: usize,
        is_next: bool,
    ) -> Result<Vec<SourceLine>, CompileError> {
        let file = current_file.unwrap_or("<input>");
        let after_origin = is_next.then(|| {
            self.current_include_origin()
                .unwrap_or(IncludeOrigin::Embedded)
        });
        let (resolved, origin) =
            self::include::resolve(self.includes, header_spec, current_file, after_origin)
                .map_err(|name| {
                    let message = format!("cannot find include '{name}'");
                    CompileError::new(message, line_number, 1).at(file, line_number, 1)
                })?;
        if self.pragma_once_headers.contains(&resolved.name) {
            return Ok(vec![SourceLine::empty(file, line_number)]);
        }
        if self
            .include_stack
            .iter()
            .any(|(name, _)| name == &resolved.name)
        {
            // A guarded header already being processed is a no-op
            // re-inclusion (its #ifndef guard is already defined), not a
            // cycle. Fall through to normal processing, whose conditional
            // machinery skips the guarded body and terminates.
            let guarded = Self::header_guard(&resolved.content)
                .is_some_and(|guard| self.macros.contains_key(&guard));
            if !guarded {
                return Err(CompileError::new(
                    format!("include cycle detected: '{}'", resolved.name),
                    line_number,
                    1,
                )
                .at(file, line_number, 1));
            }
        }
        // The root file occupies the first stack entry.
        if self.include_stack.len() > 128 {
            return Err(
                CompileError::new("include nesting is too deep", line_number, 1).at(
                    file,
                    line_number,
                    1,
                ),
            );
        }
        self.include_stack
            .push((resolved.name.clone(), Some(origin)));
        let result = self.process_lines(&resolved.content, Some(&resolved.name));
        self.include_stack.pop();
        result
    }

    fn handle_pragma(&mut self, argument: &str, current_file: Option<&str>) {
        let is_once = argument.split_whitespace().next() == Some("once");
        if !is_once {
            return;
        }
        if let Some(file) = current_file {
            self.pragma_once_headers.insert(file.to_string());
        }
    }
}

impl Default for Preprocessor<'static> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Preprocessor;
    use crate::source::{IncludeOrigin, IncludeProvider, ResolvedInclude};
    use std::cell::Cell;

    #[test]
    fn splices_backslash_newlines_before_processing() {
        let (lines, physical) = super::splice_continuations("a\\\nb\nc\\\nd\\\ne\n");
        assert_eq!(lines, vec![(1, "ab".to_string()), (3, "cde".to_string())]);
        assert_eq!(physical, 5);
    }

    #[test]
    fn multibyte_characters_in_comments_do_not_panic() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        preprocessor.process("// √\nint x;\n")?;
        preprocessor.process("/* √\n*/\nint y;\n")?;
        Ok(())
    }

    #[test]
    fn origins_survive_include_expansion() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = preprocessor.process_named("#include <cstdio>\nint value;", "main.cpp")?;

        assert!(!source.text.contains("cpp_wasm_origin"));
        let last_line = source.text.lines().count();
        let origin = source
            .origin(last_line)
            .ok_or_else(|| std::io::Error::other("missing origin"))?;
        assert_eq!(origin.file, "main.cpp");
        assert_eq!(origin.line, 2);
        Ok(())
    }

    struct CycleIncludes;

    impl IncludeProvider for CycleIncludes {
        fn read_include(&self, name: &str) -> Option<String> {
            match name {
                "cycle_a" => Some("#include <cycle_b>\n".to_string()),
                "cycle_b" => Some("#include <cycle_a>\n".to_string()),
                _ => None,
            }
        }
    }

    #[test]
    fn detects_include_cycles() -> Result<(), Box<dyn std::error::Error>> {
        let includes = CycleIncludes;
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let error = match preprocessor.process_named("#include <cycle_a>\n", "main.cpp") {
            Ok(_) => return Err("expected an include-cycle diagnostic".into()),
            Err(error) => error,
        };
        assert!(error.message.contains("include cycle"));
        assert_eq!(error.file, "cycle_b");
        Ok(())
    }

    struct EndlessIncludes {
        next: Cell<usize>,
    }

    impl IncludeProvider for EndlessIncludes {
        fn read_include(&self, _name: &str) -> Option<String> {
            let level = self.next.get();
            self.next.set(level + 1);
            Some(format!("#include <level_{level}>\n"))
        }
    }

    #[test]
    fn evaluates_if_elif_and_defined() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = preprocessor.process(
            "#define A 1\n#define B A\n#if B == 1\nint x = 1;\n#elif 1\nint x = 2;\n#else\nint x = 3;\n#endif\n#if defined(A) && !defined(MISSING)\nint y = 1;\n#endif\n",
        )?;
        assert!(source.contains("int x = 1;"));
        assert!(!source.contains("int x = 2;"));
        assert!(!source.contains("int x = 3;"));
        assert!(source.contains("int y = 1;"));
        Ok(())
    }

    #[test]
    fn handles_undef_directive() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = preprocessor.process(
            "#define FEATURE 1\n#undef FEATURE\n#ifdef FEATURE\nint bad = 1;\n#else\nint good = 1;\n#endif\n#undef NOT_DEFINED\n",
        )?;
        assert!(source.contains("int good = 1;"));
        assert!(!source.contains("int bad = 1;"));
        Ok(())
    }

    #[test]
    fn strips_comments_in_macro_definitions() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = preprocessor.process(
            "#define OFFSET /* base */ 16\n#define VAL 42 // end of line\n#if OFFSET == 16\nint x = VAL;\n#endif\n",
        )?;
        assert!(source.contains("int x = 42;"));
        Ok(())
    }

    #[test]
    fn comment_stripping_preserves_token_separation_and_literals()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = preprocessor.process(
            r#"
#define STR(s) s
#define TOK_SEP a/*comment*/b
#define LITERALS "// not a comment /* still string */ \" escaped"
#define CHAR_LIT '/'
const char* s = STR(LITERALS);
char c = STR(CHAR_LIT);
int x = STR(TOK_SEP);
"#,
        )?;
        assert!(
            source.contains(r#"const char* s = "// not a comment /* still string */ \" escaped";"#)
        );
        assert!(source.contains("char c = '/';"));
        assert!(source.contains("int x = a b;")); // Preserves token separation: 'a b', not 'ab'
        Ok(())
    }

    #[test]
    fn expands_macros_in_include_directives() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = preprocessor.process("#define HEADER <cstdio>\n#include HEADER\n")?;
        assert!(source.contains("printf"));
        Ok(())
    }

    #[test]
    fn include_name_ends_at_closing_delimiter() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = preprocessor.process(
            "#include <cstdio> // for printf
int value;",
        )?;
        assert!(source.contains("int value;"));
        Ok(())
    }

    #[test]
    fn does_not_expand_macros_in_header_names() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source =
            preprocessor.process("#define errno broken\n#include <errno.h>\nint e = EDOM;\n")?;
        assert!(source.contains("int e = 33;"));
        Ok(())
    }

    #[test]
    fn rejects_deep_if_parentheses_without_overflow() -> Result<(), Box<dyn std::error::Error>> {
        let mut preprocessor = Preprocessor::new();
        let source = format!("#if {}1{}\n#endif\n", "(".repeat(5000), ")".repeat(5000));
        let error = match preprocessor.process(&source) {
            Ok(_) => return Err("expected a nesting-depth diagnostic".into()),
            Err(error) => error,
        };
        assert!(error.message.contains("Nesting depth"));
        Ok(())
    }

    #[test]
    fn rejects_deep_include_nesting() -> Result<(), Box<dyn std::error::Error>> {
        let includes = EndlessIncludes { next: Cell::new(0) };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let error = match preprocessor.process_named("#include <root>\n", "main.cpp") {
            Ok(_) => return Err("expected an include-depth diagnostic".into()),
            Err(error) => error,
        };
        assert!(error.message.contains("too deep"));
        assert_eq!(error.file, "level_126");
        Ok(())
    }

    struct LayeredIncludes {
        dirs: Vec<Vec<(&'static str, &'static str)>>,
    }

    impl LayeredIncludes {
        fn find_from(
            &self,
            name: &str,
            start_dir: usize,
        ) -> Option<(ResolvedInclude, IncludeOrigin)> {
            for (idx, entries) in self.dirs.iter().enumerate().skip(start_dir) {
                for (file, content) in entries {
                    if *file == name {
                        return Some((
                            ResolvedInclude {
                                name: format!("dir{}/{file}", idx + 1),
                                content: (*content).to_string(),
                            },
                            IncludeOrigin::IncludeDir(idx),
                        ));
                    }
                }
            }
            None
        }
    }

    impl IncludeProvider for LayeredIncludes {
        fn read_include(&self, name: &str) -> Option<String> {
            self.find_from(name, 0).map(|(r, _)| r.content)
        }

        fn resolve_include_from(
            &self,
            name: &str,
            _including_file: Option<&str>,
            _quoted: bool,
            after_origin: Option<IncludeOrigin>,
        ) -> Option<(ResolvedInclude, IncludeOrigin)> {
            let start = match after_origin {
                Some(IncludeOrigin::IncludeDir(idx)) => idx + 1,
                Some(IncludeOrigin::Cwd) => return None,
                _ => 0,
            };
            self.find_from(name, start)
        }
    }

    #[test]
    fn has_include_next_checks_remaining_dirs() -> Result<(), Box<dyn std::error::Error>> {
        let includes = LayeredIncludes {
            dirs: vec![
                vec![(
                    "foo.h",
                    "#if __has_include_next(\"foo.h\")\nint dir1_has_next = 1;\n#include_next \"foo.h\"\n#else\nint dir1_has_next = 0;\n#endif\n",
                )],
                vec![(
                    "foo.h",
                    "#if __has_include_next(\"foo.h\")\nint dir2_has_next = 1;\n#else\nint dir2_has_next = 0;\n#endif\n",
                )],
            ],
        };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let source = preprocessor.process_named("#include \"foo.h\"\n", "main.cpp")?;
        assert!(source.text.contains("int dir1_has_next = 1;"));
        assert!(source.text.contains("int dir2_has_next = 0;"));
        Ok(())
    }

    #[test]
    fn has_include_detects_present_and_missing() -> Result<(), Box<dyn std::error::Error>> {
        let includes = LayeredIncludes {
            dirs: vec![vec![("present.h", "int p = 1;\n")]],
        };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let source = preprocessor.process_named(
            "#if __has_include(\"present.h\")\nint found = 1;\n#else\nint found = 0;\n#endif\n#if __has_include(\"missing.h\")\nint missing = 1;\n#else\nint missing = 0;\n#endif\n",
            "main.cpp",
        )?;
        assert!(source.text.contains("int found = 1;"));
        assert!(source.text.contains("int missing = 0;"));
        Ok(())
    }

    #[test]
    fn has_include_expands_macro_operands() -> Result<(), Box<dyn std::error::Error>> {
        let includes = LayeredIncludes {
            dirs: vec![
                vec![
                    ("present.h", "int p = 1;\n"),
                    (
                        "foo.h",
                        "#define NEXT_H \"foo.h\"\n#if __has_include_next(NEXT_H)\nint next_macro = 1;\n#else\nint next_macro = 0;\n#endif\n",
                    ),
                ],
                vec![("foo.h", "int from_dir2 = 2;\n")],
            ],
        };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let source = preprocessor.process_named(
            "#define H \"present.h\"\n\
             #define PICK(x) x\n\
             #if __has_include(H)\nint obj_macro = 1;\n#else\nint obj_macro = 0;\n#endif\n\
             #if __has_include(PICK(\"present.h\"))\nint fn_macro = 1;\n#else\nint fn_macro = 0;\n#endif\n\
             #include \"foo.h\"\n",
            "main.cpp",
        )?;
        assert!(source.text.contains("int obj_macro = 1;"));
        assert!(source.text.contains("int fn_macro = 1;"));
        assert!(source.text.contains("int next_macro = 1;"));
        let mut bad_pp = Preprocessor::new_with_includes(&includes);
        assert!(
            bad_pp
                .process_named(
                    "#define BAD missing\n#if __has_include(BAD)\nint x = 1;\n#endif\n",
                    "main.cpp",
                )
                .is_err(),
            "expected error for malformed macro-expanded __has_include"
        );
        Ok(())
    }

    #[test]
    fn has_include_preserves_header_punctuation() -> Result<(), Box<dyn std::error::Error>> {
        let includes = LayeredIncludes {
            dirs: vec![vec![("a),b.h", ""), ("a,b.h", "")]],
        };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let source = preprocessor.process_named(
            "#define PICK(x) x\n\
             #define HEAD <a\n\
             #define TAIL b.h>\n\
             #if __has_include(PICK(\"a),b.h\")) && __has_include(<a),b.h>) && __has_include(HEAD,TAIL)\n\
             int found = 1;\n\
             #endif\n",
            "main.cpp",
        )?;
        assert!(source.text.contains("int found = 1;"));
        Ok(())
    }

    #[test]
    fn has_include_rejects_empty_header_names() {
        let includes = LayeredIncludes { dirs: vec![] };
        for src in [
            "#if __has_include(\"\")\nint e = 1;\n#endif\n",
            "#if __has_include(<>)\nint e = 1;\n#endif\n",
        ] {
            let mut preprocessor = Preprocessor::new_with_includes(&includes);
            assert!(
                preprocessor.process_named(src, "main.cpp").is_err(),
                "expected error for empty header name: {src}"
            );
        }
    }

    #[test]
    fn include_next_skips_embedded_table_to_provider_or_fails_cleanly()
    -> Result<(), Box<dyn std::error::Error>> {
        let includes = LayeredIncludes {
            dirs: vec![vec![("errno.h", "int provider_errno = 99;\n")]],
        };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let source = preprocessor.process_named(
            "#if __has_include_next(<errno.h>)\nint has_next_errno = 1;\n#include_next <errno.h>\n#else\nint has_next_errno = 0;\n#endif\n",
            "main.cpp",
        )?;
        assert!(source.text.contains("int has_next_errno = 1;"));
        assert!(source.text.contains("int provider_errno = 99;"));

        let mut empty_pp = Preprocessor::new();
        let err = match empty_pp.process_named("#include_next <errno.h>\n", "main.cpp") {
            Ok(_) => return Err("expected missing include diagnostic".into()),
            Err(err) => err,
        };
        assert!(err.message.contains("cannot find include"));
        Ok(())
    }

    #[test]
    fn has_include_rejects_unclosed_delimiters() {
        let includes = LayeredIncludes {
            dirs: vec![vec![("present.h", "int p = 1;\n")]],
        };
        let cases = [
            "#if __has_include(\"present.h\nint x = 1;\n#endif\n",
            "#if __has_include(<foo.h) || 1\nint x = 1;\n#endif\n",
            "#if __has_include(<foo.h> || 1\nint x = 1;\n#endif\n",
            "#if __has_include(FOO\nint x = 1;\n#endif\n",
        ];
        for src in cases {
            let mut preprocessor = Preprocessor::new_with_includes(&includes);
            assert!(
                preprocessor.process_named(src, "main.cpp").is_err(),
                "expected error for malformed __has_include: {src}"
            );
        }
    }

    #[test]
    fn include_next_expands_macro_header_name() -> Result<(), Box<dyn std::error::Error>> {
        let includes = LayeredIncludes {
            dirs: vec![
                vec![(
                    "foo.h",
                    "#define NEXT_HDR \"foo.h\"\nint from_dir1 = 1;\n#include_next NEXT_HDR\n",
                )],
                vec![("foo.h", "int from_dir2 = 2;\n")],
            ],
        };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let source = preprocessor.process_named("#include \"foo.h\"\n", "main.cpp")?;
        assert!(source.text.contains("int from_dir1 = 1;"));
        assert!(source.text.contains("int from_dir2 = 2;"));
        Ok(())
    }

    #[test]
    fn header_guard_handles_comments_after_else_and_endif() {
        let includes = LayeredIncludes {
            dirs: vec![vec![
                (
                    "cyc_else.h",
                    "#ifndef CYC_E\n#define CYC_E\n#include \"cyc_else.h\"\n#else/*alt*/\n#include \"cyc_else.h\"\n#endif\n",
                ),
                (
                    "ok_endif.h",
                    "#ifndef OK_E\n#define OK_E\nint ok_e = 1;\n#endif/*OK_E*/\n",
                ),
            ]],
        };
        let mut preprocessor = Preprocessor::new_with_includes(&includes);
        let err = preprocessor
            .process_named("#include \"cyc_else.h\"\n", "main.cpp")
            .err()
            .map(|e| e.message)
            .unwrap_or_default();
        assert!(
            err.contains("include cycle detected"),
            "expected cycle diagnostic, got: {err}"
        );
        assert_eq!(
            Preprocessor::header_guard(
                "#ifndef OK_E\n#define OK_E\nint ok_e = 1;\n#endif/*OK_E*/\n"
            ),
            Some("OK_E".to_string())
        );
    }
}
