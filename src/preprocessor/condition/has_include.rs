//! Support for `__has_include` and `__has_include_next` in `#if` expressions.

use super::skip_whitespace;
use crate::diagnostics::CompileError;
use crate::preprocessor::include;
use crate::preprocessor::macros::{is_ident_continue, is_ident_start};
use crate::preprocessor::multiline::matching_paren;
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
        let after_origin = match ident.as_str() {
            "__has_include" => None,
            "__has_include_next" => Some(current_origin.unwrap_or(IncludeOrigin::Embedded)),
            _ => {
                out.push_str(&ident);
                continue;
            }
        };
        let mut cursor = index;
        skip_whitespace(&chars, &mut cursor);
        if chars.get(cursor) != Some(&'(') {
            out.push_str(&ident);
            continue;
        }
        let open_paren = cursor;
        cursor += 1;
        skip_whitespace(&chars, &mut cursor);
        let missing_paren =
            || CompileError::new(format!("missing ')' after {ident} operand"), line_number, 1);
        let malformed_header =
            || CompileError::new(format!("malformed header name in {ident}"), line_number, 1);
        let spec = match chars.get(cursor).copied() {
            Some('<') | Some('"') => {
                let direct =
                    parse_delimited_header(&chars, &mut cursor).ok_or_else(malformed_header)?;
                skip_whitespace(&chars, &mut cursor);
                if chars.get(cursor) != Some(&')') {
                    return Err(missing_paren());
                }
                cursor += 1;
                direct
            }
            _ => {
                let close = matching_paren(&chars, open_paren).ok_or_else(missing_paren)?;
                // Expand the original operand so commas survive inside the header name.
                let raw: String = chars[cursor..close].iter().collect();
                cursor = close + 1;
                let expanded = expand(raw.trim());
                let exp_chars: Vec<char> = expanded.trim().chars().collect();
                let mut exp_cursor = 0;
                parse_delimited_header(&exp_chars, &mut exp_cursor)
                    .filter(|_| exp_cursor == exp_chars.len())
                    .ok_or_else(malformed_header)?
            }
        };
        index = cursor;
        let found = include::resolve(includes, &spec, current_file, after_origin).is_ok();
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
    let offset = chars[start + 1..].iter().position(|&ch| ch == close)?;
    if offset == 0 {
        return None;
    }
    *cursor = start + offset + 2;
    Some(chars[start..*cursor].iter().collect())
}
