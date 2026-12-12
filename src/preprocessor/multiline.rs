//! Buffering of function-like macro invocations that span several lines.
//!
//! A macro invocation is one preprocessing token sequence: newlines inside its
//! argument list are ordinary whitespace ([cpp.replace]/10). cppbolt expands
//! one logical line at a time, so an invocation whose `(` and `)` are on
//! different lines is joined here before expansion.

use super::macros::{MacroDef, is_ident_continue, is_ident_start};
use super::*;
use crate::diagnostics::CompileError;

impl Preprocessor<'_> {
    /// Preprocesses logical lines, buffering lines until every function-like
    /// macro invocation they start has its closing parenthesis.
    pub(super) fn process_logical_lines(
        &mut self,
        logical_lines: Vec<(usize, String)>,
        state: &mut LineState<'_>,
    ) -> Result<(), CompileError> {
        let mut pending: Option<(usize, String)> = None;
        for (line_number, line) in logical_lines {
            if let Some((_, text)) = pending.as_mut() {
                let awaiting_call = !self.has_unterminated_invocation(text);
                if awaiting_call && line.trim_start().starts_with('#') {
                    if let Some((start, text)) = pending.take() {
                        self.emit_expanded(&text, start, state);
                    }
                    self.process_line(&line, line_number, state)?;
                    continue;
                }
                text.push('\n');
                text.push_str(&line);
                if !self.has_unterminated_invocation(text)
                    && !self.ends_with_callable_name(text)
                    && let Some((start, text)) = pending.take()
                {
                    self.emit_expanded(&text, start, state);
                }
                continue;
            }
            let active = state
                .if_stack
                .last()
                .map(|cond| cond.active)
                .unwrap_or(true);
            if active
                && !line.trim_start().starts_with('#')
                && (self.has_unterminated_invocation(&line) || self.ends_with_callable_name(&line))
            {
                pending = Some((line_number, line));
                continue;
            }
            self.process_line(&line, line_number, state)?;
        }

        if let Some((start, text)) = pending {
            let name = self
                .unterminated_invocation(&text)
                .unwrap_or_else(|| "macro".to_string());
            return Err(CompileError::new(
                format!("unterminated macro invocation '{name}'"),
                start,
                1,
            )
            .at(state.file, start, 1));
        }
        Ok(())
    }

    /// Expands a complete multi-line invocation, one output line per line of the
    /// expansion so origin mapping stays one-to-one.
    fn emit_expanded(&self, text: &str, line_number: usize, state: &mut LineState<'_>) {
        let file = state.file;
        for piece in self.expand_line(text).split('\n') {
            state.output_lines.push(SourceLine {
                text: piece.to_string(),
                file: file.to_string(),
                line: line_number,
            });
        }
    }

    /// Returns true when `text` ends with a function-like macro name, so the
    /// `(` of a call may still follow on the next line.
    fn ends_with_callable_name(&self, text: &str) -> bool {
        let trimmed = text.trim_end();
        let start = trimmed
            .rfind(|c: char| !is_ident_continue(c))
            .map(|index| index + 1)
            .unwrap_or(0);
        let name = &trimmed[start..];
        !name.is_empty() && matches!(self.macros.get(name), Some(MacroDef::Function { .. }))
    }

    /// Returns true when `text` ends inside a function-like macro invocation.
    fn has_unterminated_invocation(&self, text: &str) -> bool {
        self.unterminated_invocation(text).is_some()
    }

    /// The name of the function-like macro whose invocation is still open at
    /// the end of `text`, if any.
    fn unterminated_invocation(&self, text: &str) -> Option<String> {
        let chars: Vec<char> = text.chars().collect();
        let mut index = 0;
        while index < chars.len() {
            match chars[index] {
                '"' | '\'' => index = skip_quoted(&chars, index, chars[index]),
                '/' if chars.get(index + 1) == Some(&'/') => {
                    index = skip_line_comment(&chars, index)
                }
                '/' if chars.get(index + 1) == Some(&'*') => {
                    index = skip_block_comment(&chars, index)
                }
                c if is_ident_start(c) => {
                    let start = index;
                    while index < chars.len() && is_ident_continue(chars[index]) {
                        index += 1;
                    }
                    let ident: String = chars[start..index].iter().collect();
                    if !matches!(self.macros.get(&ident), Some(MacroDef::Function { .. })) {
                        continue;
                    }
                    let mut open = index;
                    while open < chars.len() && chars[open].is_whitespace() {
                        open += 1;
                    }
                    if chars.get(open) != Some(&'(') {
                        continue;
                    }
                    match matching_paren(&chars, open) {
                        Some(close) => index = close + 1,
                        None => return Some(ident),
                    }
                }
                _ => index += 1,
            }
        }
        None
    }
}

fn skip_quoted(chars: &[char], start: usize, quote: char) -> usize {
    let mut index = start + 1;
    while index < chars.len() {
        if chars[index] == '\\' {
            index += 2;
        } else if chars[index] == quote {
            return index + 1;
        } else {
            index += 1;
        }
    }
    index
}

fn skip_line_comment(chars: &[char], start: usize) -> usize {
    let mut index = start + 2;
    while index < chars.len() && chars[index] != '\n' {
        index += 1;
    }
    index
}

fn skip_block_comment(chars: &[char], start: usize) -> usize {
    let mut index = start + 2;
    while index < chars.len() {
        if chars[index] == '*' && chars.get(index + 1) == Some(&'/') {
            return index + 2;
        }
        index += 1;
    }
    index
}

fn matching_paren(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open;
    while index < chars.len() {
        match chars[index] {
            '"' | '\'' => {
                index = skip_quoted(chars, index, chars[index]);
                continue;
            }
            '/' if chars.get(index + 1) == Some(&'/') => {
                index = skip_line_comment(chars, index);
                continue;
            }
            '/' if chars.get(index + 1) == Some(&'*') => {
                index = skip_block_comment(chars, index);
                continue;
            }
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}
