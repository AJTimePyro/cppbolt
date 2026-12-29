//! Local constant values visible to constant-expression evaluation.

use crate::sema::classes::member_set::{MemberFilter, MemberKind, MemberLookup};

use super::eval::{ConstexprEnv, INVALID};
use crate::ast::expr::Expr;
use crate::sema::*;

impl Sema {
    /// Rewrites `sizeof(obj.member)` to a type query. The object need not be a
    /// constant when the member is static, so the operand is never evaluated.
    pub(in crate::sema) fn fold_sizeof_members(&mut self, expr: &mut Expr) {
        match expr {
            Expr::SizeofExpr(inner) if matches!(&**inner, Expr::MemberAccess { .. }) => {
                let pos = inner.pos();
                if let Ok(ty) = self.resolve_decltype_type(inner, true, None, pos.line, pos.col) {
                    *expr = Expr::SizeofType(ty.strip_reference().clone());
                }
            }
            Expr::Binary { left, right, .. } => {
                self.fold_sizeof_members(left);
                self.fold_sizeof_members(right);
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.fold_sizeof_members(cond);
                self.fold_sizeof_members(then_expr);
                self.fold_sizeof_members(else_expr);
            }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => self.fold_sizeof_members(expr),
            Expr::Call { args, .. } => {
                for arg in args {
                    self.fold_sizeof_members(arg);
                }
            }
            _ => {}
        }
    }

    /// Namespace constants plus local const values visible from the current
    /// scopes, with inner declarations shadowing outer ones.
    pub(in crate::sema) fn local_constants(&self) -> crate::collections::HashMap<String, i128> {
        let mut constants = self.static_const_values.clone();
        for scope in &self.scopes {
            for (name, value) in &scope.const_values {
                constants.insert(name.clone(), *value);
            }
        }
        constants
    }

    /// Namespace floating constants plus local ones visible from the current
    /// scopes, with inner declarations shadowing outer ones.
    pub(in crate::sema) fn local_float_constants(
        &self,
    ) -> crate::collections::HashMap<String, f64> {
        let mut floats = self.static_float_values.clone();
        for scope in &self.scopes {
            for (name, value) in &scope.float_values {
                floats.insert(name.clone(), *value);
            }
        }
        floats
    }

    /// Distinguishes an absent name from a declaration that blocks constant evaluation.
    pub(super) fn scoped_integer_constant(&self, class: &str, name: &str) -> Option<Option<i128>> {
        for scope in self.scopes.iter().rev() {
            if scope.vars.contains_key(name) {
                return Some(scope.const_values.get(name).copied());
            }
        }
        let mut owner = class.to_string();
        loop {
            if let Some(value) = self.class_integer_constant(&owner, name) {
                return Some(value);
            }
            owner = crate::name::QualifiedName::new(&owner).parent()?;
        }
    }

    pub(in crate::sema) fn class_integer_constant(
        &self,
        class: &str,
        name: &str,
    ) -> Option<Option<i128>> {
        match self.member_lookup(class, name, MemberFilter::All) {
            MemberLookup::Found { decls, .. } if decls.len() == 1 => Some(match &decls[0].kind {
                MemberKind::Static(sym) => self.static_const_values.get(&sym.name).copied(),
                MemberKind::Enumerator(key) => self.enum_values.get(key).copied(),
                _ => None,
            }),
            MemberLookup::Found { .. } | MemberLookup::Ambiguous => Some(None),
            MemberLookup::NotFound => None,
        }
    }
}

pub(super) fn lookup_identifier_constant(
    name: &str,
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if let (Some(heap_cell), Some(frame_cell)) = (env.heap, env.frame) {
        let pos = expr.pos();
        let err = || CompileError::new(INVALID, pos.line, pos.col);
        if let Some(id) = frame_cell.borrow().scopes.lookup(name) {
            let heap = heap_cell.borrow();
            let place = super::heap::Place::root(id);
            if let Some(v) = heap.read_int(&place) {
                return Ok(v);
            }
            if let Some(slot) = heap.get(id)
                && let super::heap::ConstValue::Pointer(super::values::ConstPointer::Object(
                    gname,
                    offset,
                )) = &slot.value
            {
                let key = format!("[{}]", offset);
                if let Some(v) = env
                    .object_fields(gname)
                    .and_then(|values| values.get(&key))
                    .copied()
                    .or_else(|| {
                        if *offset != 0 {
                            return None;
                        }
                        env.constants
                            .and_then(|c| c.get(gname))
                            .copied()
                            .or_else(|| {
                                env.sema
                                    .and_then(|s| s.static_const_values.get(gname))
                                    .copied()
                            })
                    })
                {
                    return Ok(v);
                }
            }
            return Err(err());
        }
        if let Some((place, 0)) = super::values::resolve_place(expr, env) {
            return heap_cell.borrow().read_int(&place).ok_or_else(err);
        }
    }
    if env.frame.is_none()
        && !name.contains("::")
        && let Some(sema) = env.sema
        && let Some(class) = env.current_class.or(sema.current_class.as_deref())
        && let Some(value) = sema.scoped_integer_constant(class, name)
    {
        let pos = expr.pos();
        return value.ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col));
    }
    if let Some(value) = env.lookup_in_namespace(name, |key| {
        env.constants
            .and_then(|values| values.get(key))
            .copied()
            .or_else(|| {
                let sema = env.sema?;
                sema.static_const_values.get(key).copied().or_else(|| {
                    let (owner, member) = Sema::split_static_member_name(key)?;
                    let owner = sema.formed_member_class(owner)?;
                    sema.class_integer_constant(&owner, member).flatten()
                })
            })
    }) {
        return Ok(value);
    }
    if let Some(sema) = env.sema {
        if let Some(cls) = env.current_class.or(sema.current_class.as_deref())
            && let Some(value) = sema.static_const_values.get(&format!("{cls}::{name}"))
        {
            return Ok(*value);
        }
        let plain = crate::name::QualifiedName::new(name).plain();
        if let Some(v) = sema
            .enum_values
            .get(name)
            .or_else(|| sema.enum_values.get(plain))
        {
            return Ok(*v);
        }
    }
    let pos = expr.pos();
    Err(CompileError::new(INVALID, pos.line, pos.col))
}
