//! Object-like and function-like macro definition and expansion.

mod expand;

use super::Preprocessor;
use super::lines::strip_comments;
use crate::collections::HashSet;
use crate::diagnostics::CompileError;

#[derive(Clone, Debug)]
pub(in crate::preprocessor) enum MacroDef {
    Object(String),
    Function { params: Vec<String>, body: String },
}

/// The result of expanding one macro.
pub(in crate::preprocessor) enum MacroExpansion {
    /// The name is not a macro and is kept as it is.
    NotAMacro,
    /// The expansion and the index just after it.
    Expanded(String, usize),
    /// The expansion, joined with the following source tokens.
    Joined(String),
}

/// One function-like macro definition.
pub(in crate::preprocessor) struct FunctionMacro<'a> {
    /// The parameter names.
    pub(in crate::preprocessor) params: &'a [String],
    /// The replacement body.
    pub(in crate::preprocessor) body: &'a str,
    /// The macro name.
    pub(in crate::preprocessor) ident: &'a str,
}

/// The result of expanding one function-like macro.
pub(in crate::preprocessor) enum FunctionExpansion {
    /// The macro was not called: the name is kept as it is.
    NotACall,
    /// The expansion and the index just after the closing parenthesis.
    Expanded(String, usize),
}

impl Preprocessor<'_> {
    pub(in crate::preprocessor) fn parse_define(
        &mut self,
        rest: &str,
        line_number: usize,
    ) -> Result<(), CompileError> {
        let cleaned = strip_comments(rest);
        let rest = cleaned.trim();
        if rest.is_empty() {
            return Err(CompileError::new("Empty #define directive", line_number, 1));
        }

        if let Some(open_paren) = rest.find('(') {
            let name = &rest[..open_paren];
            if !name.contains(char::is_whitespace) && is_valid_ident(name) {
                let after_open = &rest[open_paren + 1..];
                if let Some(close_paren) = after_open.find(')') {
                    let params = after_open[..close_paren]
                        .split(',')
                        .map(str::trim)
                        .filter(|param| !param.is_empty())
                        .map(str::to_string)
                        .collect();
                    let body = after_open[close_paren + 1..].trim().to_string();
                    self.macros
                        .insert(name.to_string(), MacroDef::Function { params, body });
                    return Ok(());
                }
            }
        }

        let name = rest.split_whitespace().next().unwrap_or("");
        if !is_valid_ident(name) {
            return Err(CompileError::new(
                format!("Invalid macro name '{}'", name),
                line_number,
                1,
            ));
        }
        let body = rest[name.len()..].trim().to_string();
        self.macros.insert(name.to_string(), MacroDef::Object(body));
        Ok(())
    }

    /// Expands macros in one line, rescanning replacement lists.
    ///
    /// The `disabled` set implements the standard "painted blue" rule: a macro
    /// name is not expanded again while its own replacement list is being
    /// rescanned, so self-recursive and mutually recursive definitions
    /// terminate. The same set is threaded through argument pre-expansion and
    /// nested object/function macros.
    pub(in crate::preprocessor) fn expand_line(&self, line: &str) -> String {
        let mut disabled = HashSet::default();
        self.expand_with_hide_set(line, &mut disabled)
    }

    /// Expands the macros in `text`.
    ///
    /// `disabled` holds the macros that are currently being expanded, so a
    /// recursive macro stops instead of looping forever.
    pub(in crate::preprocessor) fn expand_with_hide_set(
        &self,
        text: &str,
        disabled: &mut HashSet<String>,
    ) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut result = String::new();
        let mut index = 0;

        while index < chars.len() {
            if chars[index] == '"' || chars[index] == '\'' {
                index = copy_quoted(&chars, index, &mut result);
                continue;
            }
            if chars[index] == '/' && chars.get(index + 1) == Some(&'/') {
                while index < chars.len() && chars[index] != '\n' {
                    result.push(chars[index]);
                    index += 1;
                }
                continue;
            }
            if !is_ident_start(chars[index]) {
                result.push(chars[index]);
                index += 1;
                continue;
            }

            let start = index;
            while index < chars.len() && is_ident_continue(chars[index]) {
                index += 1;
            }
            let ident: String = chars[start..index].iter().collect();
            if ident == "__FILE__" {
                result.push_str(&escape_string_literal(self.current_file()));
                continue;
            }
            if ident == "__LINE__" {
                result.push_str(&self.current_line.to_string());
                continue;
            }
            let Some(definition) = self.macros.get(&ident) else {
                result.push_str(&ident);
                continue;
            };
            if disabled.contains(&ident) {
                result.push_str(&ident);
                continue;
            }

            match self.expand_macro(definition, &ident, &chars, index, disabled) {
                MacroExpansion::Expanded(expanded, end_index) => {
                    result.push_str(&expanded);
                    index = end_index;
                }
                MacroExpansion::Joined(joined) => {
                    result.push_str(&joined);
                    return result;
                }
                MacroExpansion::NotAMacro => result.push_str(&ident),
            }
        }

        result
    }

    /// Rescans an expansion together with the following source tokens when the
    /// expansion ends in a function-like macro name and the next non-space
    /// source character is `(`. This makes `ID(INC)(4)` expand `INC`, whose
    /// invocation continues in the original token stream.
    pub(in crate::preprocessor) fn expand_joined(
        &self,
        expanded: &str,
        tail: &[char],
        exclude: &str,
        disabled: &mut HashSet<String>,
    ) -> Option<String> {
        let trimmed = expanded.trim_end();
        let start = trailing_ident_start(trimmed);
        let name = &trimmed[start..];
        if name.is_empty() || name == exclude || !is_valid_ident(name) {
            return None;
        }
        if !matches!(self.macros.get(name), Some(MacroDef::Function { .. })) {
            return None;
        }
        let mut next = 0;
        while next < tail.len() && tail[next].is_whitespace() {
            next += 1;
        }
        if tail.get(next) != Some(&'(') {
            return None;
        }
        let tail: String = tail.iter().collect();
        Some(self.expand_with_hide_set(&format!("{expanded}{tail}"), disabled))
    }
}

pub(in crate::preprocessor) fn copy_quoted(
    chars: &[char],
    start: usize,
    out: &mut String,
) -> usize {
    let end = advance_quoted_literal(chars, start);
    out.extend(&chars[start..end]);
    end
}

pub(in crate::preprocessor) fn is_predefined_location_macro(name: &str) -> bool {
    matches!(name, "__FILE__" | "__LINE__")
}

pub(in crate::preprocessor) fn is_valid_ident(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if is_ident_start(first) => chars.all(is_ident_continue),
        _ => false,
    }
}

pub(in crate::preprocessor) fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

pub(in crate::preprocessor) fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Index of the variable-arguments parameter, if any.
fn variadic_index(params: &[String]) -> Option<usize> {
    params.iter().position(|p| p == "..." || p.ends_with("..."))
}

/// Position of `ident` in the parameter list. `__VA_ARGS__` maps to the
/// ellipsis parameter; a GNU named variadic `args...` also answers to `args`.
fn parameter_index(params: &[String], ident: &str) -> Option<usize> {
    if ident == "__VA_ARGS__" {
        return variadic_index(params);
    }
    params
        .iter()
        .position(|p| p == ident || p.strip_suffix("...") == Some(ident))
}

/// Byte index at which the trailing identifier of `text` starts.
pub(in crate::preprocessor) fn trailing_ident_start(text: &str) -> usize {
    text.char_indices()
        .rev()
        .find(|(_, c)| !is_ident_continue(*c))
        .map(|(index, c)| index + c.len_utf8())
        .unwrap_or(0)
}

fn is_digit_separator(chars: &[char], quote_index: usize) -> bool {
    if quote_index == 0 || chars[quote_index] != '\'' {
        return false;
    }
    let mut start = quote_index;
    while start > 0
        && (chars[start - 1].is_ascii_alphanumeric()
            || chars[start - 1] == '_'
            || chars[start - 1] == '\'')
    {
        start -= 1;
    }
    chars[start].is_ascii_digit()
}

/// Advances past a quoted string or character literal starting at `start`,
/// returning the index immediately after the closing quote (or `chars.len()`
/// if unclosed).
pub(super) fn advance_quoted_literal(chars: &[char], start: usize) -> usize {
    let quote = chars[start];
    if is_digit_separator(chars, start) {
        return start + 1;
    }
    let mut index = start + 1;
    while index < chars.len() {
        let sc = chars[index];
        if sc == '\\' && index + 1 < chars.len() {
            index += 2;
        } else if sc == quote {
            return index + 1;
        } else {
            index += 1;
        }
    }
    index
}

pub(in crate::preprocessor) fn extract_macro_args(
    chars: &[char],
    open_paren_index: usize,
) -> Option<(Vec<String>, usize)> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut depth = 1usize;
    let mut index = open_paren_index + 1;

    while index < chars.len() {
        let c = chars[index];
        match c {
            '"' | '\'' => {
                index = copy_quoted(chars, index, &mut current);
                continue;
            }
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let cleaned = strip_comments(&current);
                    let trimmed = cleaned.trim();
                    if !trimmed.is_empty() || !args.is_empty() {
                        args.push(trimmed.to_string());
                    }
                    return Some((args, index + 1));
                }
                current.push(c);
            }
            ',' if depth == 1 => {
                let cleaned = strip_comments(&current);
                args.push(cleaned.trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
        index += 1;
    }

    None
}

pub(in crate::preprocessor) fn substitute_body(
    body: &str,
    params: &[String],
    raw_args: &[String],
    expanded_args: &[String],
) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut result = String::new();
    let mut index = 0;

    while index < chars.len() {
        if chars[index] == '"' || chars[index] == '\'' {
            index = copy_quoted(&chars, index, &mut result);
            continue;
        }
        if chars[index] == '#' {
            if chars.get(index + 1) == Some(&'#') {
                result.push_str("##");
                index += 2;
                continue;
            }
            let mut probe = index + 1;
            while probe < chars.len() && chars[probe].is_whitespace() {
                probe += 1;
            }
            let start = probe;
            while probe < chars.len() && is_ident_continue(chars[probe]) {
                probe += 1;
            }
            let ident: String = chars[start..probe].iter().collect();
            if let Some(position) = parameter_index(params, &ident) {
                result.push_str(&stringize(
                    raw_args.get(position).map_or("", String::as_str),
                ));
                index = probe;
                continue;
            }
            result.push('#');
            index += 1;
            continue;
        }
        if !is_ident_start(chars[index]) {
            result.push(chars[index]);
            index += 1;
            continue;
        }
        let start = index;
        while index < chars.len() && is_ident_continue(chars[index]) {
            index += 1;
        }
        let ident: String = chars[start..index].iter().collect();
        if let Some(position) = parameter_index(params, &ident) {
            let mut probe_before = start;
            while probe_before > 0 && chars[probe_before - 1].is_whitespace() {
                probe_before -= 1;
            }
            let preceded_by_hash_hash = probe_before >= 2
                && chars[probe_before - 1] == '#'
                && chars[probe_before - 2] == '#';

            let mut probe_after = index;
            while probe_after < chars.len() && chars[probe_after].is_whitespace() {
                probe_after += 1;
            }
            let followed_by_hash_hash = probe_after + 1 < chars.len()
                && chars[probe_after] == '#'
                && chars[probe_after + 1] == '#';

            if preceded_by_hash_hash || followed_by_hash_hash {
                result.push_str(raw_args.get(position).map_or("", String::as_str));
            } else {
                result.push_str(expanded_args.get(position).map_or("", String::as_str));
            }
        } else {
            result.push_str(&ident);
        }
    }

    apply_token_paste(&result)
}

fn escape_string_literal(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        if c == '\\' || c == '"' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn stringize(argument: &str) -> String {
    let trimmed = argument.trim();
    let mut out = String::from("\"");
    let mut prev_is_space = false;
    for c in trimmed.chars() {
        if c.is_whitespace() {
            if !prev_is_space {
                out.push(' ');
                prev_is_space = true;
            }
        } else {
            prev_is_space = false;
            if c == '\\' || c == '"' {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out.push('"');
    out
}

/// Applies the `##` token-paste operator to a substituted replacement list.
fn apply_token_paste(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '"' || chars[index] == '\'' {
            index = copy_quoted(&chars, index, &mut out);
            continue;
        }
        if chars[index] == '#' && chars.get(index + 1) == Some(&'#') {
            while out.ends_with(char::is_whitespace) {
                out.pop();
            }
            index += 2;
            while index < chars.len() && chars[index].is_whitespace() {
                index += 1;
            }
            continue;
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests;
