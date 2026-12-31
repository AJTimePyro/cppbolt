//! Named-type and decltype resolution helpers.

use crate::parser::*;

impl Parser {
    /// The qualifier of a qualified-id is dependent when it mentions an
    /// active type parameter or an in-scope alias rooted in one.
    pub(in crate::parser) fn dependent_qualifier<'a>(&self, id: &'a str) -> Option<&'a str> {
        let (base, _) = id.rsplit_once("::")?;
        let mut seen = Vec::new();
        let dependent = base
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|part| !part.is_empty())
            .any(|part| self.is_dependent_type_name(part, &mut seen));
        dependent.then_some(base)
    }

    fn is_dependent_type_name(&self, name: &str, seen: &mut Vec<String>) -> bool {
        if self
            .active_type_params
            .iter()
            .flatten()
            .any(|param| param == name)
        {
            return true;
        }
        if seen.len() >= 16 || seen.iter().any(|s| s == name) {
            return false;
        }
        let alias_ty = self
            .scoped_aliases
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .or_else(|| {
                self.active_struct_scopes.iter().rev().find_map(|scope| {
                    let short = QualifiedName::new(scope).class_short_name();
                    self.type_aliases
                        .get(&format!("{scope}::{name}"))
                        .or_else(|| self.type_aliases.get(&format!("{short}::{name}")))
                })
            });
        let Some(ty) = alias_ty else {
            return false;
        };
        seen.push(name.to_string());
        let result = self.is_type_dependent(ty, seen);
        seen.pop();
        result
    }

    fn is_type_dependent(&self, ty: &Type, seen: &mut Vec<String>) -> bool {
        match ty {
            Type::TypeParam(_) => true,
            Type::Struct(s) => s
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .filter(|part| !part.is_empty())
                .any(|part| self.is_dependent_type_name(part, seen)),
            Type::TemplateInstance { name, args } => {
                self.is_dependent_type_name(name, seen)
                    || args.iter().any(|arg| self.is_type_dependent(arg, seen))
            }
            Type::Pointer(inner)
            | Type::Reference(inner)
            | Type::RvalueReference(inner)
            | Type::Const(inner)
            | Type::Array(inner, _) => self.is_type_dependent(inner, seen),
            _ => false,
        }
    }

    /// C++17 requires `template` before the name of a dependent template in
    /// a qualified-id. The parser otherwise treats `<...>` as a comparison.
    pub(in crate::parser) fn require_template_disambiguator(
        &self,
        id: &str,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        if self.last_qualified_template_kw {
            return Ok(());
        }
        if let Some(base) = self.dependent_qualifier(id) {
            let member = id.rsplit_once("::").map_or(id, |(_, m)| m);
            return Err(CompileError::new(
                format!(
                    "use 'template' keyword to treat '{member}' as a dependent template name in '{base}'"
                ),
                pos.0,
                pos.1,
            ));
        }
        Ok(())
    }

    /// Validates the `typename` and `template` disambiguators on a named type.
    pub(in crate::parser) fn check_type_disambiguators(
        &self,
        id: &str,
        is_typename: bool,
    ) -> Result<(), CompileError> {
        let pos = (self.current().line, self.current().col);
        // Short-circuit: outside leniency-free contexts with recording
        // off, dependent-qualifier scanning is wasted work.
        if !is_typename
            && (self.typename_leniency.get() == 0 || self.record_bare_dependent.get())
            && let Some(base) = self.dependent_qualifier(id)
        {
            // Inside the current instantiation `typename` is optional; for
            // any other dependent qualifier it is required. The leniency
            // counter (speculative declaration and class-member paths)
            // accepts the dependent spelling without it; statement-like
            // declaration sites re-check the recording afterwards and
            // reject bare forms there, as clang++ does, while class
            // members keep the leniency clang++ accepts as an extension.
            let base_short = QualifiedName::new(base).class_short_name();
            let current = self
                .active_struct_scopes
                .iter()
                .any(|scope| QualifiedName::new(scope).class_short_name() == base_short);
            if !current {
                if self.typename_leniency.get() == 0 {
                    return Err(CompileError::new(
                        format!(
                            "need 'typename' before '{id}' because '{base}' is a dependent scope"
                        ),
                        pos.0,
                        pos.1,
                    ));
                }
                if self.record_bare_dependent.get() {
                    let mut recorded = self.bare_dependent_leniency.borrow_mut();
                    if recorded.is_none() {
                        *recorded = Some((id.to_string(), base.to_string(), pos.0, pos.1));
                    }
                }
            }
        }
        if self.peek() == &TokenKind::Lt && id.contains("::") {
            self.require_template_disambiguator(id, pos)?;
        }
        Ok(())
    }

    /// Clears the bare-dependent-type recording before a speculative
    /// declaration parse whose success will be re-checked.
    pub(in crate::parser) fn clear_bare_dependent_record(&self) {
        *self.bare_dependent_leniency.borrow_mut() = None;
        self.record_bare_dependent.set(true);
    }

    /// The `typename`-required error for a bare dependent type accepted
    /// under leniency during the current speculative parse, if any.
    pub(in crate::parser) fn bare_dependent_error(&self) -> Option<CompileError> {
        self.bare_dependent_leniency
            .borrow_mut()
            .take()
            .map(|(id, base, line, col)| {
                CompileError::new(
                    format!("need 'typename' before '{id}' because '{base}' is a dependent scope"),
                    line,
                    col,
                )
            })
    }

    pub(in crate::parser) fn parse_decltype_specifier(&mut self) -> Result<Type, CompileError> {
        self.advance();
        self.expect(TokenKind::LParen)?;
        if self.peek() == &TokenKind::KwAuto && self.peek_ahead(1) == &TokenKind::RParen {
            self.advance();
            self.advance();
            return Ok(Type::DecltypeAuto);
        }
        if self.peek() == &TokenKind::KwNullptr {
            self.advance();
            self.expect(TokenKind::RParen)?;
            return Ok(Type::Nullptr);
        }

        // A second `(` may wrap the whole operand. C++17 gives an
        // unparenthesized id-expression or member access the declared type,
        // so record which form we saw.
        let start = self.pos;
        let mut parenthesized = None;
        if self.peek() == &TokenKind::LParen {
            self.advance();
            if let Ok(expr) = self.parse_expr()
                && self.peek() == &TokenKind::RParen
            {
                self.advance();
                if self.peek() == &TokenKind::RParen {
                    parenthesized = Some(expr);
                }
            }
            if parenthesized.is_none() {
                self.pos = start;
            }
        }
        let is_parenthesized = parenthesized.is_some();
        let expr = match parenthesized {
            Some(expr) => expr,
            None => self.parse_expr()?,
        };
        self.expect(TokenKind::RParen)?;
        Ok(Type::Decltype {
            expr: Box::new(expr),
            parenthesized: is_parenthesized,
            alias: None,
        })
    }

    pub(in crate::parser) fn resolve_named_struct_fallback(
        &self,
        id: &str,
        is_typename: bool,
        pos: (usize, usize),
    ) -> Result<Type, CompileError> {
        let (line, col) = pos;
        if QualifiedName::new(id).in_std() {
            let plain = QualifiedName::new(id).plain();
            if self.known_types.contains(plain) {
                return Ok(Type::Struct(plain.to_string()));
            }
            if !self.preserve_std_unknown_types {
                return Err(CompileError::new(
                    format!("Unknown type '{}'", id),
                    line,
                    col,
                ));
            }
        }
        if self.allow_unknown_types
            || is_typename
            || self.known_types.contains(&format!("std::{}", id))
            || self.is_template_member_type(id)
        {
            return Ok(Type::Struct(id.to_string()));
        }
        Err(CompileError::new(
            format!("Unknown type '{}'", id),
            line,
            col,
        ))
    }

    /// Qualifies an unqualified type name only when the qualified spelling is
    /// known, leaving names from outer scopes and template parameters alone.
    /// Mirrors the rule `parse_named_type` applies to class names.
    pub(in crate::parser) fn qualify_known_name(
        &self,
        name: &str,
        known: &HashSet<String>,
    ) -> String {
        if name.contains("::") || self.is_active_type_param(name) {
            return name.to_string();
        }
        let candidate = if let Some(enclosing) = self.active_struct_scopes.last() {
            format!("{}::{}", enclosing, name)
        } else if self.current_namespace.is_empty() {
            return name.to_string();
        } else {
            format!("{}::{}", self.current_namespace.join("::"), name)
        };
        if known.contains(&candidate) {
            candidate
        } else {
            name.to_string()
        }
    }

    pub(in crate::parser) fn is_template_member_type(&self, id: &str) -> bool {
        let plain = QualifiedName::new(id).plain();
        if let Some(gt) = plain.rfind('>')
            && plain[gt..].starts_with(">::")
        {
            let base = plain.split('<').next().unwrap_or(plain);
            return self.is_known_template(base);
        }
        if let Some((base, _member)) = plain.split_once("::") {
            return self.is_active_type_param(base)
                || self.is_alias_owner(base)
                || self.known_types.contains(base);
        }
        false
    }
}
