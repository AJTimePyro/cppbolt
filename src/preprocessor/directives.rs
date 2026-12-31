//! Handling of one preprocessor line.

use super::lines::{directive_column, split_directive};
use super::*;
use crate::diagnostics::CompileError;

impl<'a> Preprocessor<'a> {
    /// Preprocesses one logical line and appends the produced lines.
    pub(super) fn process_line(
        &mut self,
        line: &str,
        line_number: usize,
        state: &mut LineState<'_>,
    ) -> Result<(), CompileError> {
        let effective_line = state.effective_line(line_number);
        self.current_line = effective_line;
        let trimmed = line.trim();

        if !trimmed.starts_with('#') {
            let active = state
                .if_stack
                .last()
                .map(|cond| cond.active)
                .unwrap_or(true);
            state.output_lines.push(SourceLine {
                text: if active {
                    self.expand_line(line)
                } else {
                    String::new()
                },
                file: self.current_file().to_string(),
                line: effective_line,
            });
            return Ok(());
        }

        let file = self.current_file().to_string();
        let directive_line = trimmed[1..].trim_start();
        let (directive, argument) = split_directive(directive_line);

        if self
            .handle_conditional(directive, argument, &mut state.if_stack, effective_line)
            .map_err(|error| {
                let col = error.col;
                error.at(file.as_str(), effective_line, col)
            })?
        {
            state
                .output_lines
                .push(SourceLine::empty(file.as_str(), effective_line));
            return Ok(());
        }

        if !state
            .if_stack
            .last()
            .map(|cond| cond.active)
            .unwrap_or(true)
        {
            state
                .output_lines
                .push(SourceLine::empty(file.as_str(), effective_line));
            return Ok(());
        }

        self.handle_directive(
            directive,
            argument,
            line,
            line_number,
            file.as_str(),
            effective_line,
            state,
        )
    }

    /// Handles one directive.
    #[allow(clippy::too_many_arguments)]
    fn handle_directive(
        &mut self,
        directive: &str,
        argument: &str,
        line: &str,
        line_number: usize,
        file: &str,
        logical_line: usize,
        state: &mut LineState<'_>,
    ) -> Result<(), CompileError> {
        match directive {
            "include" | "include_next" => {
                // A header-name argument is not macro-expanded; only the
                // pp-tokens form is (for example `#include HEADER`).
                let expanded = if argument.starts_with('<') || argument.starts_with('"') {
                    argument.to_string()
                } else {
                    self.expand_line(argument)
                };
                let included = self.handle_include(
                    &expanded,
                    state.current_file,
                    logical_line,
                    directive == "include_next",
                )?;
                state.output_lines.extend(included);
            }
            "define" => {
                self.parse_define(argument, logical_line)?;
                state
                    .output_lines
                    .push(SourceLine::empty(file, logical_line));
            }
            "undef" => {
                self.handle_undef(argument, logical_line)?;
                state
                    .output_lines
                    .push(SourceLine::empty(file, logical_line));
            }
            "pragma" => {
                self.handle_pragma(argument, state.current_file);
                state
                    .output_lines
                    .push(SourceLine::empty(file, logical_line));
            }
            "line" => {
                self.handle_line_directive(argument, line_number, state)?;
                let updated_file = self.current_file().to_string();
                state
                    .output_lines
                    .push(SourceLine::empty(&updated_file, state.effective_line(line_number)));
            }
            "error" => {
                let col = directive_column(line);
                let message = if argument.is_empty() {
                    "#error".to_string()
                } else {
                    format!("#error {argument}")
                };
                return Err(CompileError::new(message, logical_line, col).at(
                    file,
                    logical_line,
                    col,
                ));
            }
            "warning" => {
                let col = directive_column(line);
                let message = if argument.is_empty() {
                    "#warning".to_string()
                } else {
                    format!("#warning {argument}")
                };
                eprintln!("{file}:{logical_line}:{col}: warning: {message}");
                state
                    .output_lines
                    .push(SourceLine::empty(file, logical_line));
            }
            _ => state
                .output_lines
                .push(SourceLine::empty(file, logical_line)),
        }
        Ok(())
    }

    fn handle_undef(&mut self, argument: &str, line_number: usize) -> Result<(), CompileError> {
        let name = argument.split_whitespace().next().unwrap_or("");
        if !macros::is_valid_ident(name) {
            return Err(CompileError::new(
                format!("Invalid macro name in #undef '{}'", name),
                line_number,
                1,
            ));
        }
        self.macros.remove(name);
        Ok(())
    }

    fn handle_line_directive(
        &mut self,
        argument: &str,
        physical_line: usize,
        state: &mut LineState<'_>,
    ) -> Result<(), CompileError> {
        let cleaned = super::lines::strip_comments(argument);
        let expanded = self.expand_line(&cleaned);
        let trimmed = expanded.trim();
        let file = self.current_file();
        let line_err = |msg: &str| CompileError::new(msg, physical_line, 1).at(file, physical_line, 1);

        let num_end = trimmed
            .char_indices()
            .find(|(_, c)| !c.is_ascii_digit())
            .map(|(i, _)| i)
            .unwrap_or(trimmed.len());
        if num_end == 0 {
            return Err(line_err("expected positive line number in #line directive"));
        }
        let target: u64 = trimmed[..num_end]
            .parse()
            .map_err(|_| line_err("invalid line number in #line directive"))?;
        if target == 0 || target > 2_147_483_647 {
            return Err(line_err("#line number out of range (1..=2147483647)"));
        }

        let rest = trimmed[num_end..].trim();
        if !rest.is_empty() {
            let Some(inner) = rest.strip_prefix('"') else {
                return Err(line_err("expected filename string in #line directive"));
            };
            let mut name = String::new();
            let mut chars = inner.chars();
            let mut closed = false;
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(next) = chars.next() {
                        name.push(next);
                    }
                } else if c == '"' {
                    closed = true;
                    break;
                } else {
                    name.push(c);
                }
            }
            if !closed {
                return Err(line_err("unterminated filename string in #line directive"));
            }
            if !chars.as_str().trim().is_empty() {
                return Err(line_err(
                    "unexpected tokens after filename in #line directive",
                ));
            }
            self.virtual_file = Some(name);
        }

        state.line_delta = target as i64 - (physical_line as i64 + 1);
        Ok(())
    }
}
