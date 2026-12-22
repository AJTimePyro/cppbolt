//! Scalar and pointer functional-style explicit type conversions (`T()`, `T(x)`).

use crate::sema::*;

impl Sema {
    fn resolve_scalar_call_type(&self, name: &str) -> Option<Type> {
        let trimmed = name.trim();
        if let Some(ty) = self
            .type_aliases
            .get(trimmed)
            .cloned()
            .or_else(|| self.lookup_type_alias(trimmed))
            .or_else(|| {
                let plain = crate::QualifiedName::new(trimmed).plain().to_string();
                if self.scoped_enums.contains(trimmed) || self.scoped_enums.contains(&plain) {
                    Some(self.enum_type(&plain))
                } else {
                    None
                }
            })
            .or_else(|| Type::from_scalar_name(trimmed))
        {
            return Some(ty);
        }
        self.resolve_pointer_type_spelling(trimmed)
    }

    fn resolve_pointer_type_spelling(&self, name: &str) -> Option<Type> {
        if !name.contains('*') {
            return None;
        }
        let mut rest = name.trim();
        let mut wrappers = Vec::new();
        while !rest.is_empty() {
            if let Some(prefix) = rest.strip_suffix('*') {
                wrappers.push(false);
                rest = prefix.trim_end();
            } else if let Some(prefix) = rest.strip_suffix("const")
                && prefix
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_whitespace() || c == '*')
            {
                wrappers.push(true);
                rest = prefix.trim_end();
            } else {
                break;
            }
        }
        if !wrappers.iter().any(|&is_const| !is_const) {
            return None;
        }
        let mut is_pointee_const = false;
        if let Some(stripped) = rest.strip_prefix("const ") {
            is_pointee_const = true;
            rest = stripped.trim_start();
        }
        let mut ty = if rest == "void" {
            Type::Void
        } else if let Some(scalar) = self.resolve_scalar_call_type(rest) {
            scalar
        } else if self.struct_layouts.contains_key(rest) {
            Type::Struct(rest.to_string())
        } else {
            return None;
        };
        if is_pointee_const {
            ty = Type::Const(Box::new(ty));
        }
        for &is_const in wrappers.iter().rev() {
            ty = if is_const {
                Type::Const(Box::new(ty))
            } else {
                Type::Pointer(Box::new(ty))
            };
        }
        Some(ty)
    }

    pub(in crate::sema) fn try_scalar_call(
        &mut self,
        name: &str,
        args: &mut [Expr],
        pos: ExprPos,
    ) -> Result<Option<(Type, Expr)>, CompileError> {
        // A cv-qualified scalar prvalue is adjusted to the unqualified type
        // ([expr.type]/2), so `const int(x)` is an `int`.
        let bare = name
            .trim()
            .strip_prefix("const ")
            .map_or(name, |rest| rest.trim_start());
        let Some(ty) = self.resolve_scalar_call_type(bare) else {
            return Ok(None);
        };
        if !ty.is_scalar() {
            return Ok(None);
        }
        if args.len() > 1 {
            return Err(CompileError::new(
                "scalar functional cast requires 0 or 1 arguments",
                pos.line,
                pos.col,
            ));
        }
        if args.is_empty() {
            return Ok(Some((ty.clone(), zero_literal_for_type(&ty))));
        }
        let mut arg = args[0].clone();
        let arg_ty = self.analyze_expr(&mut arg)?;
        let enum_explicit = matches!(ty.strip_const(), Type::Enum(_)) && arg_ty.is_integer();
        if !enum_explicit && !self.can_assign_expr(&ty, &arg_ty, Some(&arg)) {
            return Err(CompileError::new(
                format!(
                    "cannot convert '{}' to '{}' in functional cast",
                    arg_ty.to_c_type(),
                    ty.to_c_type()
                ),
                pos.line,
                pos.col,
            ));
        }
        let cast = Expr::Cast {
            kind: CastKind::Functional,
            target_type: ty.clone(),
            expr: Box::new(arg),
        };
        Ok(Some((ty, cast)))
    }
}
