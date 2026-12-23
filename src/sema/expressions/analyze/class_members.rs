//! Member-name resolution inside expressions: class-scope constants,
//! qualified members and the implicit `this` of a member function.

use crate::sema::classes::member_set::{MemberFilter, MemberKind, MemberLookup};
use crate::sema::*;

/// A `Class::member` id-expression resolved against the class hierarchy.
pub(in crate::sema) enum QualifiedClassMember {
    /// Canonical symbol name and type of a static data member.
    Static(String, Type),
    /// Folded value and enum type of an enumerator.
    Enumerator(i64, Type),
}

impl Sema {
    /// A static data member, enumerator or qualified field inherited from a
    /// base class, found through the declaration set
    /// ([class.member.lookup]/4, /9).
    pub(in crate::sema) fn resolve_inherited_class_constant(
        &mut self,
        expr: &mut Expr,
        class: &str,
        name: &str,
    ) -> Option<Type> {
        // A static data member or enumerator inherited from a base class is
        // found through the declaration set ([class.member.lookup]/4, /9).
        let MemberLookup::Found { decls, .. } = self.member_lookup(class, name, MemberFilter::All)
        else {
            return None;
        };
        for decl in decls {
            match &decl.kind {
                MemberKind::Static(sym) => {
                    let ty = sym.ty.clone();
                    if let Some(val) = self.static_const_values.get(&sym.name).copied() {
                        *expr = Expr::IntLiteral(val, ty.clone());
                    } else {
                        *expr = Expr::Identifier(sym.name.clone());
                    }
                    return Some(ty);
                }
                MemberKind::Enumerator(qual) => {
                    let val = *self.enum_values.get(qual)?;
                    let enum_ty = self
                        .enum_types
                        .get(qual)
                        .map(|t| self.enum_type(t))
                        .unwrap_or(Type::Int);
                    *expr = Expr::IntLiteral(val as i128, enum_ty.clone());
                    return Some(enum_ty);
                }
                MemberKind::Field(field) => {
                    // A qualified non-static field names `this->Class::field`;
                    // a function without `this` cannot name an instance member,
                    // and an ambiguous base is rejected by [expr.ref]/5.
                    if self.current_func_lacks_this
                        || self.base_subobject_path_count(class, &decl.owner) != 1
                    {
                        return None;
                    }
                    let ty = field.ty.clone();
                    *expr = Expr::MemberAccess {
                        object: Box::new(Expr::This),
                        member: format!("{}::{}", decl.owner, field.name),
                        is_arrow: true,
                        pos: ExprPos::new(self.current_line, self.current_col),
                    };
                    return Some(ty);
                }
                _ => {}
            }
        }
        None
    }

    /// The last-resort resolutions of an id-expression: a qualified member of
    /// a base class, a member of the current class, or a function name.
    pub(in crate::sema) fn resolve_remaining_identifier(
        &mut self,
        expr: &mut Expr,
        name: &mut String,
    ) -> Result<Type, CompileError> {
        if let Some(member) = self.resolve_qualified_class_member(name)? {
            return Ok(match member {
                QualifiedClassMember::Static(qual, ty) => {
                    *name = qual;
                    ty
                }
                QualifiedClassMember::Enumerator(value, ty) => {
                    *expr = Expr::IntLiteral(value as i128, ty.clone());
                    ty
                }
            });
        }
        if let Some(cls) = self.current_class.clone() {
            let owned_name = name.clone();
            return self.analyze_class_member_identifier(expr, &cls, &owned_name);
        }
        if let Some(ty) = self.resolve_function_identifier(name) {
            return Ok(ty);
        }
        Err(CompileError::unresolved_name(
            format!("Undeclared variable or identifier '{}'", name),
            self.current_line,
            self.current_col,
        ))
    }

    /// A flat alias can shadow a base's declaration set; for a class-qualified
    /// name the merged lookup is authoritative ([class.member.lookup]/4).
    pub(in crate::sema) fn resolve_shadowing_alias(
        &mut self,
        expr: &mut Expr,
        name: &mut String,
        var: &VarSymbol,
    ) -> Result<Option<Type>, CompileError> {
        if !var.is_global || *name == var.name {
            return Ok(None);
        }
        match self.resolve_qualified_class_member(name)? {
            Some(QualifiedClassMember::Static(qual, ty)) => {
                *name = qual;
                Ok(Some(ty))
            }
            Some(QualifiedClassMember::Enumerator(value, ty)) => {
                *expr = Expr::IntLiteral(value as i128, ty.clone());
                Ok(Some(ty))
            }
            None => Ok(None),
        }
    }

    /// Resolves a `Class::member` id-expression where the class part names a
    /// class in the hierarchy: a static data member or an enumerator of a base
    /// class ([expr.ref]/2, [class.member.lookup]/4, /9).
    pub(in crate::sema) fn resolve_qualified_class_member(
        &mut self,
        name: &str,
    ) -> Result<Option<QualifiedClassMember>, CompileError> {
        let Some((head, rest)) = name.split_once("::") else {
            return Ok(None);
        };
        let head_class = if self.struct_layouts.contains_key(head) {
            head.to_string()
        } else if let Some(alias) = QualifiedName::new(head).implicit_alias()
            && self.struct_layouts.contains_key(alias.as_ref())
        {
            alias.into_owned()
        } else {
            return Ok(None);
        };
        let pos = ExprPos::new(self.current_line, self.current_col);
        let (naming_class, member) = self.resolve_qualified_member_target(&head_class, rest);
        if let Some((qual, ty)) = self.resolve_member_static_variable(&naming_class, member, pos)? {
            return Ok(Some(QualifiedClassMember::Static(qual, ty)));
        }
        let decls = match self.member_lookup(&naming_class, member, MemberFilter::All) {
            MemberLookup::Found { decls, .. } => decls,
            MemberLookup::Ambiguous => {
                return Err(CompileError::new(
                    format!("reference to '{}' is ambiguous", member),
                    self.current_line,
                    self.current_col,
                ));
            }
            MemberLookup::NotFound => return Ok(None),
        };
        for decl in decls {
            match &decl.kind {
                MemberKind::Static(sym) => {
                    return Ok(Some(QualifiedClassMember::Static(
                        sym.name.clone(),
                        sym.ty.clone(),
                    )));
                }
                MemberKind::Enumerator(qual) => {
                    let Some(value) = self.enum_values.get(qual).copied() else {
                        continue;
                    };
                    let ty = self
                        .enum_types
                        .get(qual)
                        .map(|t| self.enum_type(t))
                        .unwrap_or(Type::Int);
                    return Ok(Some(QualifiedClassMember::Enumerator(value, ty)));
                }
                _ => {}
            }
        }
        Ok(None)
    }

    pub(in crate::sema) fn analyze_global_identifier(
        &self,
        name: &mut String,
    ) -> Result<Type, CompileError> {
        let global_name = name.strip_prefix("::").unwrap_or(name);
        if let Some(var) = self
            .global_vars
            .get(global_name)
            .or_else(|| self.lookup_var(global_name))
        {
            return Ok(var.ty.clone());
        }
        self.resolve_function_identifier(name).ok_or_else(|| {
            CompileError::unresolved_name(
                format!("Undeclared variable or identifier '{}'", name),
                self.current_line,
                self.current_col,
            )
        })
    }

    pub(in crate::sema) fn resolve_unqualified_instance_field(
        &self,
        name: &str,
    ) -> Option<(Expr, Type)> {
        let class = self.current_class.as_deref()?;
        if self.current_func_lacks_this
            || name.contains("::")
            || self
                .scopes
                .iter()
                .any(|scope| scope.vars.contains_key(name) || scope.using_decls.contains_key(name))
        {
            return None;
        }
        let field = self.find_field_in_class(class, name)?;
        let mut ty = field.ty;
        if self.current_func_is_const && !field.is_mutable && !ty.is_reference() && !ty.is_const() {
            ty = Type::Const(Box::new(ty));
        }
        let member = Expr::MemberAccess {
            object: Box::new(Expr::This),
            member: name.to_string(),
            is_arrow: true,
            pos: ExprPos::new(self.current_line, self.current_col),
        };
        Some((member, ty))
    }

    /// Resolves an identifier against the current class's members.
    pub(in crate::sema) fn analyze_class_member_identifier(
        &mut self,
        expr: &mut Expr,
        cls: &str,
        name: &str,
    ) -> Result<Type, CompileError> {
        if let Some(context) = self.lambda_this.last().cloned()
            && let Some(fld) = self.find_field_in_class(&context.class, name)
        {
            let pos = ExprPos::new(self.current_line, self.current_col);
            *expr = Expr::MemberAccess {
                object: Box::new(crate::sema::expressions::lambda_this::lambda_member_object(
                    &context, pos,
                )),
                member: name.to_string(),
                is_arrow: !context.is_copy,
                pos,
            };
            let mut ret_ty = fld.ty.clone();
            if context.is_const && !fld.is_mutable && !ret_ty.is_reference() && !ret_ty.is_const() {
                ret_ty = Type::Const(Box::new(ret_ty));
            }
            return Ok(ret_ty);
        }
        if let Some(ty) = self.resolve_class_scope_constant(expr, cls, name) {
            return Ok(ty);
        }
        if self.find_method_in_class(cls, name).is_some()
            || self.functions.contains_key(name)
            || self
                .functions
                .contains_key(QualifiedName::new(name).alternate().as_ref())
        {
            return Ok(Type::Function {
                return_type: Box::new(Type::Int),
                param_types: Vec::new(),
                qualifiers: FunctionQualifiers::default(),
            });
        }
        // A nested class is in the scope of its enclosing classes, so a member
        // of `S::I` can name `S`'s statics unqualified ([basic.scope.class]/1).
        let mut scope = QualifiedName::new(cls).parent();
        while let Some(current) = scope {
            if let Some(ty) = self.resolve_class_scope_constant(expr, &current, name) {
                return Ok(ty);
            }
            scope = QualifiedName::new(&current).parent();
        }
        // A lambda body sees the class that lexically encloses it.
        let lambda_classes = self.lambda_enclosing_classes.clone();
        for enclosing in lambda_classes.iter().rev() {
            if let Some(ty) = self.resolve_class_scope_constant(expr, enclosing, name) {
                return Ok(ty);
            }
        }
        Err(CompileError::unresolved_name(
            format!("Undeclared variable or identifier '{}'", name),
            self.current_line,
            self.current_col,
        ))
    }

    /// Resolves `name` as a static data member or enumerator declared in
    /// `class`, rewriting `expr` to its qualified spelling or folded value.
    pub(in crate::sema) fn resolve_class_scope_constant(
        &mut self,
        expr: &mut Expr,
        class: &str,
        name: &str,
    ) -> Option<Type> {
        // A qualified name resolves its class part in the hierarchy first.
        let (target_class, member) = self.resolve_qualified_member_target(class, name);
        let class = target_class.as_str();
        let name = member;
        let qual = format!("{}::{}", class, name);
        if let Some(var) = self.lookup_var(&qual) {
            let var = var.clone();
            // An inherited static is registered under its declaring class;
            // use that spelling so codegen finds the emitted symbol.
            let canonical = if var.is_global && var.name != qual {
                var.name.clone()
            } else {
                qual
            };
            if let Some(val) = self.static_const_values.get(&canonical).copied() {
                *expr = Expr::IntLiteral(val, var.ty.clone());
            } else {
                *expr = Expr::Identifier(canonical);
            }
            return Some(var.ty.clone());
        }
        if let Some(&val) = self.enum_values.get(&qual) {
            let enum_ty = self
                .enum_types
                .get(&qual)
                .map(|t| self.enum_type(t))
                .unwrap_or(Type::Int);
            *expr = Expr::IntLiteral(val as i128, enum_ty.clone());
            return Some(enum_ty);
        }
        self.resolve_inherited_class_constant(expr, class, name)
    }
}
