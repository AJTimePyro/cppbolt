//! General compiler intrinsics for construction-related type queries.
//!
//! cppbolt evaluates `noexcept(T(declval<T&&>()))` before substituting a
//! dependent type, so the standard library asks the compiler directly about
//! the concrete type. Sema and codegen share the query because constant
//! initializers bypass sema call resolution.

use super::template_deduce::{parse_types_list, split_template_call_name};
use super::*;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;

impl Sema {
    /// Replaces a construction-trait call with a boolean literal.
    pub(super) fn try_type_trait_builtin(
        &self,
        name: &str,
        pos: crate::ast::expr::ExprPos,
    ) -> Result<Option<Expr>, CompileError> {
        let Some((base, args)) = split_template_call_name(name) else {
            return Ok(None);
        };
        let Some(query) = Self::trait_query(base) else {
            return Ok(None);
        };
        let types = parse_types_list(args, &[])?;
        let Some(ty) = types.into_iter().next() else {
            return Err(CompileError::new(
                format!("'{base}' needs one type argument"),
                pos.line,
                pos.col,
            ));
        };
        Ok(Some(Expr::BoolLiteral(self.construction_query(query, &ty))))
    }

    /// The same query for codegen, which sees calls in constant initializers.
    pub(crate) fn type_trait_builtin_value(&self, name: &str) -> Option<bool> {
        let (base, args) = split_template_call_name(name)?;
        let query = Self::trait_query(base)?;
        let types = parse_types_list(args, &[]).ok()?;
        let ty = types.into_iter().next()?;
        Some(self.construction_query(query, &ty))
    }

    fn trait_query(base: &str) -> Option<TraitQuery> {
        match QualifiedName::new(base).plain() {
            "__cppbolt_is_nothrow_move_constructible" => Some(TraitQuery::NothrowMove),
            "__cppbolt_is_copy_constructible" => Some(TraitQuery::Copy),
            _ => None,
        }
    }

    fn construction_query(&self, query: TraitQuery, ty: &Type) -> bool {
        let clean = ty.strip_reference().strip_const();
        let Type::Struct(name) = clean else {
            return clean.is_scalar() || clean.is_pointer() || matches!(clean, Type::Enum(_));
        };
        let short = QualifiedName::new(name).class_short_name();
        let key = match query {
            TraitQuery::NothrowMove => crate::name::move_ctor_key(short),
            TraitQuery::Copy => crate::name::copy_ctor_key(short),
        };
        if self.deleted_functions.contains(&key) {
            return false;
        }
        if let Some(layout) = self.struct_layouts.get(name)
            && layout.private_members.contains(&key)
        {
            return false;
        }
        let arg = match query {
            TraitQuery::NothrowMove => Type::RvalueReference(Box::new(Type::Struct(name.clone()))),
            TraitQuery::Copy => {
                Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(name.clone())))))
            }
        };
        match self.find_constructor_for(name, &[arg], None) {
            Some(sig) => match query {
                TraitQuery::NothrowMove => sig.qualifiers.is_noexcept,
                TraitQuery::Copy => true,
            },
            None => false,
        }
    }
}

#[derive(Clone, Copy)]
enum TraitQuery {
    NothrowMove,
    Copy,
}
