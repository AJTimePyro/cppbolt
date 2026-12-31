//! Support for the `defined` operator in `#if` expressions.

use super::skip_whitespace;
use crate::collections::HashMap;
use crate::preprocessor::macros::{
    MacroDef, is_ident_continue, is_ident_start, is_predefined_location_macro,
};

/// Rewrites `defined(NAME)` and `defined NAME` before macro expansion, as the
/// standard requires.
pub(in crate::preprocessor) fn replace_defined(
    argument: &str,
    macros: &HashMap<String, MacroDef>,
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
        if ident != "defined" {
            out.push_str(&ident);
            continue;
        }
        skip_whitespace(&chars, &mut index);
        let parenthesized = chars.get(index) == Some(&'(');
        if parenthesized {
            index += 1;
            skip_whitespace(&chars, &mut index);
        }
        let name_start = index;
        while index < chars.len() && is_ident_continue(chars[index]) {
            index += 1;
        }
        let name: String = chars[name_start..index].iter().collect();
        if parenthesized {
            skip_whitespace(&chars, &mut index);
            if chars.get(index) == Some(&')') {
                index += 1;
            }
        }
        out.push(
            if macros.contains_key(&name) || is_predefined_location_macro(&name) {
                '1'
            } else {
                '0'
            },
        );
    }
    out
}
