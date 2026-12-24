//! Support for `__has_include` and `__has_include_next` in `#if` expressions.

use super::defined::{is_ident_continue, is_ident_start};
use crate::diagnostics::CompileError;
use crate::preprocessor::include;
use crate::source::{IncludeOrigin, IncludeProvider};

/// Rewrites `__has_include(<h>)`, `__has_include("h")`,
/// `__has_include_next(<h>)`, and `__has_include_next("h")` before macro
/// expansion of the surrounding line, replacing each valid operand with `'1'`
/// if the header resolves and `'0'` otherwise. Macro operands inside `(...)`
/// are expanded before lookup (`[cpp.cond]/1`). Unclosed delimiters, missing
/// `)`, empty header names, and malformed macro expansions return an error.
pub(in crate::preprocessor) fn replace_has_include(
    argument: &str,
    includes: &dyn IncludeProvider,
    current_file: Option<&str>,
    current_origin: Option<IncludeOrigin>,
    line_number: usize,
    expand: impl Fn(&str) -> String,
) -> Result<String, CompileError> {
    let chars: Vec<char> = argument.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        if !is_ident_start(chars[index]) {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        let start = index;
        while index < chars.len() && is_ident_continue(chars[index]) {
            index += 1;
        }
        let ident: String = chars[start..index].iter().collect();
        let is_next = match ident.as_str() {
            "__has_include" => false,
            "__has_include_next" => true,
            _ => {
                out.push_str(&ident);
                continue;
            }
        };
        let mut cursor = index;
        while cursor < chars.len() && chars[cursor].is_whitespace() {
            cursor += 1;
        }
        if chars.get(cursor) != Some(&'(') {
            out.push_str(&ident);
            continue;
        }
        cursor += 1;
        while cursor < chars.len() && chars[cursor].is_whitespace() {
            cursor += 1;
        }
        let spec = match chars.get(cursor).copied() {
            Some('<') | Some('"') => {
                let Some(direct) = parse_delimited_header(&chars, &mut cursor) else {
                    return Err(CompileError::new(
                        format!("malformed header name in {ident}"),
                        line_number,
                        1,
                    ));
                };
                while cursor < chars.len() && chars[cursor].is_whitespace() {
                    cursor += 1;
                }
                if chars.get(cursor) != Some(&')') {
                    return Err(CompileError::new(
                        format!("missing ')' after {ident} operand"),
                        line_number,
                        1,
                    ));
                }
                cursor += 1;
                Some(direct)
            }
            _ => {
                let raw_start = cursor;
                let mut depth = 0usize;
                let mut closed_paren = false;
                while cursor < chars.len() {
                    match chars[cursor] {
                        '"' | '\'' => {
                            cursor =
                                crate::preprocessor::macros::advance_quoted_literal(&chars, cursor);
                        }
                        '(' => {
                            depth += 1;
                            cursor += 1;
                        }
                        ')' if depth == 0 => {
                            closed_paren = true;
                            break;
                        }
                        ')' => {
                            depth -= 1;
                            cursor += 1;
                        }
                        _ => cursor += 1,
                    }
                }
                if !closed_paren {
                    return Err(CompileError::new(
                        format!("missing ')' after {ident} operand"),
                        line_number,
                        1,
                    ));
                }
                let raw: String = chars[raw_start..cursor].iter().collect();
                cursor += 1;
                let expanded = expand(raw.trim());
                let exp_chars: Vec<char> = expanded.trim().chars().collect();
                let mut exp_cursor = 0;
                let parsed = parse_delimited_header(&exp_chars, &mut exp_cursor);
                let Some(header) = parsed.filter(|_| exp_cursor == exp_chars.len()) else {
                    return Err(CompileError::new(
                        format!("malformed header name in {ident}"),
                        line_number,
                        1,
                    ));
                };
                Some(header)
            }
        };
        index = cursor;
        let found = match spec {
            Some(header) if is_next => {
                include::resolve_next(includes, &header, current_file, current_origin).is_some()
            }
            Some(header) => {
                include::resolve_with_origin(includes, &header, current_file).is_some()
            }
            None => false,
        };
        out.push(if found { '1' } else { '0' });
    }
    Ok(out)
}

fn parse_delimited_header(chars: &[char], cursor: &mut usize) -> Option<String> {
    let close = match chars.get(*cursor).copied()? {
        '<' => '>',
        '"' => '"',
        _ => return None,
    };
    let start = *cursor;
    *cursor += 1;
    while *cursor < chars.len() && chars[*cursor] != close {
        *cursor += 1;
    }
    if chars.get(*cursor) != Some(&close) {
        return None;
    }
    *cursor += 1;
    if *cursor - start <= 2 {
        return None;
    }
    Some(chars[start..*cursor].iter().collect())
}
