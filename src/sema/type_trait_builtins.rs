//! General compiler intrinsics for construction-related type queries.
//!
//! cppbolt evaluates `noexcept(T(declval<T&&>()))` before substituting a
//! dependent type, so the standard library asks the compiler directly about
//! the concrete type. Sema and codegen share the query because constant
//! initializers bypass sema call resolution.

use super::template_deduce::{
    fill_default_template_args, parse_types_list, split_template_call_name,
};
use super::*;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;

impl Sema {
    /// Evaluates `__is_empty(T)` according to C++17 `[meta.unary.prop]`.
    pub(crate) fn is_empty_type(
        &self,
        ty: &Type,
        pos: (usize, usize),
    ) -> Result<bool, CompileError> {
        let Type::Struct(name) = ty.strip_const() else {
            return Ok(false);
        };
        let plain = QualifiedName::new(name).plain();
        if self.incomplete_structs.contains(name) || self.incomplete_structs.contains(plain) {
            return Err(CompileError::new(
                format!("invalid application of '__is_empty' to an incomplete type '{name}'"),
                pos.0,
                pos.1,
            ));
        }
        let Some(layout) = self
            .struct_layouts
            .get(name)
            .or_else(|| self.struct_layouts.get(&*plain))
        else {
            return Err(CompileError::new(
                format!("invalid application of '__is_empty' to an incomplete type '{name}'"),
                pos.0,
                pos.1,
            ));
        };
        Ok(layout.fields.is_empty() && !layout.has_vtable)
    }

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
            "__cppbolt_is_move_constructible" => Some(TraitQuery::Move),
            "__cppbolt_is_nothrow_copy_constructible" => Some(TraitQuery::NothrowCopy),
            _ => None,
        }
    }

    /// Resolve a written type to the instantiated struct name a query needs.
    /// Codegen has only an immutable `Sema`, so default template arguments are
    /// filled from the registered class template without instantiating again.
    fn resolve_query_type(&self, ty: &Type) -> Type {
        if let Type::TemplateInstance { name, args } = ty {
            let plain = QualifiedName::new(name).plain();
            let params = self
                .class_templates
                .get(name)
                .or_else(|| self.class_templates.get(&*plain));
            if let Some((_, params)) = params
                && let Ok(effective) = fill_default_template_args(name, params, args, (0, 0))
            {
                let canonical = effective
                    .iter()
                    .map(|a| a.to_c_type())
                    .collect::<Vec<_>>()
                    .join(", ");
                let inst = format!("{plain}<{canonical}>");
                if self.struct_layouts.contains_key(&inst) {
                    return Type::Struct(inst);
                }
            }
        }
        ty.clone()
    }

    fn construction_query(&self, query: TraitQuery, written: &Type) -> bool {
        // References are always copy- and move-constructible.
        if matches!(written, Type::Reference(_) | Type::RvalueReference(_)) {
            return true;
        }
        let ty = self.resolve_query_type(written);
        let clean = ty.strip_const();
        if !matches!(clean, Type::Struct(_)) {
            return clean.is_scalar() || clean.is_pointer();
        }
        let Type::Struct(name) = clean else {
            return false;
        };
        let short = QualifiedName::new(name).class_short_name();
        let deleted = |query: TraitQuery| {
            let (short_key, full_key) = match query {
                TraitQuery::NothrowMove | TraitQuery::Move => (
                    crate::name::move_ctor_key(short),
                    crate::name::move_ctor_key(name.as_str()),
                ),
                TraitQuery::Copy | TraitQuery::NothrowCopy => (
                    crate::name::copy_ctor_key(short),
                    crate::name::copy_ctor_key(name.as_str()),
                ),
            };
            self.deleted_functions.contains(&short_key)
                || self.deleted_functions.contains(&full_key)
                || self
                    .struct_layouts
                    .get(name)
                    .is_some_and(|l| l.private_members.contains(&short_key))
        };
        if deleted(query) {
            return false;
        }
        let arg = match query {
            TraitQuery::NothrowMove | TraitQuery::Move => {
                Type::RvalueReference(Box::new(Type::Struct(name.clone())))
            }
            TraitQuery::Copy | TraitQuery::NothrowCopy => {
                Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(name.clone())))))
            }
        };
        match self.find_constructor_for(name, &[arg], None) {
            Some(sig) => match query {
                TraitQuery::NothrowMove | TraitQuery::NothrowCopy => sig.qualifiers.is_noexcept,
                TraitQuery::Move | TraitQuery::Copy => true,
            },
            None => {
                // No user-declared constructor means the implicitly declared
                // copy and move constructors are available and non-throwing
                // when the class has no destructor-defined subobjects.
                !self.structs_with_dtor.contains(short)
                    && !self.structs_with_dtor.contains(name.as_str())
            }
        }
    }
}

#[derive(Clone, Copy)]
enum TraitQuery {
    NothrowMove,
    NothrowCopy,
    Move,
    Copy,
}
