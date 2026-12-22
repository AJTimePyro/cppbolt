//! The macro expansion of one line.

use super::*;
use super::{
    FunctionExpansion, FunctionMacro, MacroDef, MacroExpansion, extract_macro_args, substitute_body,
};

impl<'a> Preprocessor<'a> {
    /// Expands the macro `ident` at the current position.
    pub(in crate::preprocessor) fn expand_macro(
        &self,
        definition: &MacroDef,
        ident: &str,
        chars: &[char],
        index: usize,
        disabled: &mut HashSet<String>,
    ) -> MacroExpansion {
        match definition {
            MacroDef::Object(body) => {
                let expanded = self.expand_object_macro(body, ident, disabled);
                if let Some(joined) =
                    self.expand_joined(&expanded, &chars[index..], ident, disabled)
                {
                    return MacroExpansion::Joined(joined);
                }
                MacroExpansion::Expanded(expanded, index)
            }
            MacroDef::Function { params, body } => {
                let definition = FunctionMacro {
                    params,
                    body,
                    ident,
                };
                match self.expand_function_macro(&definition, chars, index, disabled) {
                    FunctionExpansion::Expanded(expanded, end_index) => {
                        if let Some(joined) =
                            self.expand_joined(&expanded, &chars[end_index..], ident, disabled)
                        {
                            return MacroExpansion::Joined(joined);
                        }
                        MacroExpansion::Expanded(expanded, end_index)
                    }
                    FunctionExpansion::NotACall => MacroExpansion::NotAMacro,
                }
            }
        }
    }

    /// Expands an object-like macro.
    fn expand_object_macro(
        &self,
        body: &str,
        ident: &str,
        disabled: &mut HashSet<String>,
    ) -> String {
        disabled.insert(ident.to_string());
        let expanded = self.expand_with_hide_set(body, disabled);
        disabled.remove(ident);
        expanded
    }

    /// Expands a function-like macro at the call site.
    fn expand_function_macro(
        &self,
        definition: &FunctionMacro<'_>,
        chars: &[char],
        index: usize,
        disabled: &mut HashSet<String>,
    ) -> FunctionExpansion {
        let FunctionMacro {
            params,
            body,
            ident,
        } = *definition;
        let mut call_start = index;
        while call_start < chars.len() && chars[call_start].is_whitespace() {
            call_start += 1;
        }
        if chars.get(call_start) != Some(&'(') {
            return FunctionExpansion::NotACall;
        }
        let Some((mut raw_args, end_index)) = extract_macro_args(chars, call_start) else {
            return FunctionExpansion::NotACall;
        };
        // [cpp.replace]/12: the trailing arguments, commas included, form the
        // single variable-arguments item.
        if let Some(v) = variadic_index(params) {
            let merged = if raw_args.len() > v {
                raw_args[v..].join(", ")
            } else {
                String::new()
            };
            raw_args.truncate(v);
            raw_args.push(merged);
        }
        // [cpp.replace]/11: f() is one empty argument; pad missing ones and
        // drop extras so substitution can index by parameter position.
        if !params.is_empty() && raw_args.is_empty() {
            raw_args.push(String::new());
        }
        raw_args.resize(params.len(), String::new());
        let expanded_args: Vec<String> = raw_args
            .iter()
            .map(|arg| self.expand_with_hide_set(arg, disabled))
            .collect();
        let substituted = substitute_body(body, params, &raw_args, &expanded_args);
        disabled.insert(ident.to_string());
        let expanded = self.expand_with_hide_set(&substituted, disabled);
        disabled.remove(ident);
        FunctionExpansion::Expanded(expanded, end_index)
    }
}
