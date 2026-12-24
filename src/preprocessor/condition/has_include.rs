//! Support for `__has_include` and `__has_include_next` in `#if` expressions.

use super::defined::{is_ident_continue, is_ident_start};
use crate::preprocessor::include;
use crate::source::{IncludeOrigin, IncludeProvider};

/// Rewrites `__has_include(<h>)`, `__has_include("h")`,
/// `__has_include_next(<h>)`, and `__has_include_next("h")` before macro
/// expansion, replacing each occurrence with `'1'` if the header resolves and
/// `'0'` otherwise.
pub(in crate::preprocessor) fn replace_has_include(
    argument: &str,
    includes: &dyn IncludeProvider,
    current_file: Option<&str>,
    current_origin: Option<IncludeOrigin>,
) -> String {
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
        let spec_start = cursor;
        let closed_delim = match chars.get(cursor).copied() {
            Some('<') => {
                cursor += 1;
                while cursor < chars.len() && chars[cursor] != '>' {
                    cursor += 1;
                }
                if chars.get(cursor) == Some(&'>') {
                    cursor += 1;
                    true
                } else {
                    false
                }
            }
            Some('"') => {
                cursor += 1;
                while cursor < chars.len() && chars[cursor] != '"' {
                    cursor += 1;
                }
                if chars.get(cursor) == Some(&'"') {
                    cursor += 1;
                    true
                } else {
                    false
                }
            }
            _ => {
                while cursor < chars.len() && chars[cursor] != ')' {
                    cursor += 1;
                }
                false
            }
        };
        let spec: String = chars[spec_start..cursor].iter().collect();
        while cursor < chars.len() && chars[cursor].is_whitespace() {
            cursor += 1;
        }
        let closed_paren = if chars.get(cursor) == Some(&')') {
            cursor += 1;
            true
        } else {
            false
        };
        index = cursor;
        let found = if closed_delim && closed_paren {
            if is_next {
                include::resolve_next(includes, spec.trim(), current_file, current_origin).is_some()
            } else {
                include::resolve_with_origin(includes, spec.trim(), current_file).is_some()
            }
        } else {
            false
        };
        out.push(if found { '1' } else { '0' });
    }
    out
}
