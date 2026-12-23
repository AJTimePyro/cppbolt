//! Member access: resolving `object.member` and the class it names.

use crate::sema::classes::member_set::{MemberFilter, MemberKind, MemberLookup};

use crate::sema::*;

mod access;

impl Sema {
    pub(in crate::sema) fn analyze_member(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let (obj_ty, member, is_arrow, pos) = {
            let Expr::MemberAccess {
                object,
                member,
                is_arrow,
                pos,
            } = expr
            else {
                return Err(crate::internal_error!(
                    self.current_line,
                    self.current_col,
                    "unexpected expression kind"
                ));
            };
            let obj_ty = self.analyze_expr(object)?;
            (obj_ty, member.clone(), *is_arrow, *pos)
        };
        let (mut struct_name, is_target_const) = self.member_struct_name(&obj_ty, is_arrow, pos)?;
        // Member lookup needs the class definition, even when the object type
        // was only formed as a lazy template argument.
        let mut owner = Type::Struct(struct_name.clone());
        self.complete_object_type(&mut owner, pos.line, pos.col)?;
        if let Type::Struct(completed) = owner {
            struct_name = completed;
        }
        let access_name = member.split('<').next().unwrap_or(&member);

        self.check_member_access(&struct_name, access_name, pos)?;

        if let Some((value, ty)) = self.member_enumerator(&struct_name, &member) {
            // [expr.ref]/4.5: a member enumerator is a prvalue of the enum.
            *expr = Expr::IntLiteral(value as i128, ty.clone());
            Ok(ty)
        } else if let Some(fld) = self.find_field_in_class(&struct_name, &member) {
            self.check_field_base_access(&struct_name, &member, pos)?;
            self.check_using_access(&struct_name, access_name, pos)?;
            let mut ret_ty = fld.ty.clone();
            // [dcl.stc]/9: a mutable member keeps its type through a const
            // object or const member function.
            if is_target_const && !fld.is_mutable && !ret_ty.is_reference() && !ret_ty.is_const() {
                ret_ty = Type::Const(Box::new(ret_ty));
            }
            Ok(ret_ty)
        } else if let Some((_, ty)) =
            self.resolve_member_static_variable(&struct_name, &member, pos)?
        {
            Ok(ty)
        } else if self.find_method_in_class(&struct_name, &member).is_some() {
            Ok(Type::Function {
                return_type: Box::new(Type::Int),
                param_types: Vec::new(),
                qualifiers: FunctionQualifiers::default(),
            })
        } else {
            Err(CompileError::new(
                format!("No member named '{}' in struct '{}'", member, struct_name),
                pos.line,
                pos.col,
            ))
        }
    }

    /// The value and type of the member enumerator `member` reachable from
    /// `class_name`. An enumerator ignores the subobject set ([class.member.lookup]/9).
    fn member_enumerator(&self, class_name: &str, member: &str) -> Option<(i64, Type)> {
        let MemberLookup::Found { decls, .. } =
            self.member_lookup(class_name, member, MemberFilter::All)
        else {
            return None;
        };
        for decl in decls {
            if let MemberKind::Enumerator(qual) = &decl.kind {
                let value = *self.enum_values.get(qual)?;
                let ty = self
                    .enum_types
                    .get(qual)
                    .map(|t| self.enum_type(t))
                    .unwrap_or(Type::Int);
                return Some((value, ty));
            }
        }
        None
    }

    pub(in crate::sema) fn resolve_member_static_variable(
        &mut self,
        class_name: &str,
        member: &str,
        pos: ExprPos,
    ) -> Result<Option<(String, Type)>, CompileError> {
        // A qualified member path names a class in the hierarchy first.
        let (target_class, member) = self.resolve_qualified_member_target(class_name, member);
        let class_name = target_class.as_str();
        if class_name.is_empty() {
            return Ok(None);
        }
        let qual = format!("{class_name}::{member}");
        if member.contains('<')
            && let Some(ty) = self.resolve_variable_template_use(
                &qual,
                (pos.line, pos.col),
                self.unevaluated_operand,
            )?
        {
            return Ok(Some((qual, ty)));
        }
        match self.member_lookup(class_name, member, MemberFilter::All) {
            MemberLookup::Found { decls, .. } if decls.len() == 1 => match &decls[0].kind {
                MemberKind::Static(sym) => Ok(Some((sym.name.clone(), sym.ty.clone()))),
                _ => Ok(None),
            },
            MemberLookup::Found { decls, .. }
                if !decls
                    .iter()
                    .any(|decl| matches!(decl.kind, MemberKind::Static(_))) =>
            {
                Ok(None)
            }
            MemberLookup::Ambiguous
                if matches!(
                    self.member_lookup(class_name, member, MemberFilter::StaticData),
                    MemberLookup::NotFound
                ) =>
            {
                Ok(None)
            }
            MemberLookup::Found { .. } | MemberLookup::Ambiguous => Err(CompileError::new(
                format!("reference to '{}' is ambiguous", member),
                pos.line,
                pos.col,
            )),
            MemberLookup::NotFound => Ok(None),
        }
    }

    pub(in crate::sema) fn resolve_static_member_constexpr(
        &self,
        object: &Expr,
        member: &str,
        pos: ExprPos,
    ) -> Option<i128> {
        if !matches!(
            object,
            Expr::Identifier(_) | Expr::This | Expr::TypedInitList { .. }
        ) {
            return None;
        }
        let mut probe = self.clone();
        let mut obj = object.clone();
        let obj_ty = probe.analyze_unevaluated_expr(&mut obj).ok()?;
        let (struct_name, _) = probe.member_struct_name(&obj_ty, false, pos).ok()?;
        let (qual, _) = probe
            .resolve_member_static_variable(&struct_name, member, pos)
            .ok()??;
        probe.static_const_values.get(&qual).copied()
    }

    /// Resolves the class and pointee constness of a member access target.
    pub(in crate::sema) fn member_struct_name(
        &mut self,
        obj_ty: &Type,
        is_arrow: bool,
        pos: ExprPos,
    ) -> Result<(String, bool), CompileError> {
        if is_arrow {
            let stripped = obj_ty.strip_reference().strip_const();
            if let Type::Pointer(inner) = stripped {
                match inner.strip_reference().strip_const() {
                    Type::Struct(s) => Ok((s.clone(), inner.strip_reference().is_const())),
                    _ => Err(CompileError::new(
                        "Arrow member access on non-struct pointer",
                        pos.line,
                        pos.col,
                    )),
                }
            } else if let Type::Struct(sname) = stripped {
                let receiver_const = receiver_is_const_type(obj_ty);
                self.resolve_and_instantiate_arrow_chain(sname, receiver_const, pos)
            } else {
                Err(CompileError::new(
                    "Arrow member access on non-pointer",
                    pos.line,
                    pos.col,
                ))
            }
        } else {
            let stripped = obj_ty.strip_const();
            let target_ty = if let Type::Reference(inner) | Type::RvalueReference(inner) = stripped
            {
                inner.strip_const()
            } else {
                stripped
            };
            match target_ty {
                Type::Struct(s) => Ok((s.clone(), receiver_is_const_type(obj_ty))),
                _ => Err(CompileError::new(
                    "Dot member access on non-struct",
                    pos.line,
                    pos.col,
                )),
            }
        }
    }

    pub(in crate::sema) fn resolve_and_instantiate_arrow_chain(
        &mut self,
        initial_class: &str,
        initial_const: bool,
        pos: ExprPos,
    ) -> Result<(String, bool), CompileError> {
        walk_arrow_chain(initial_class, initial_const, pos, |class, is_const| {
            let Some(sig) = self.find_method_in_class_for_receiver(class, "operator->", is_const)
            else {
                return Ok(None);
            };
            self.instantiate_pending_method(&sig.mangled_name)?;
            Ok(Some(sig))
        })
    }

    pub(crate) fn resolve_arrow_struct_name(
        &self,
        initial_class: &str,
        initial_const: bool,
        pos: ExprPos,
    ) -> Result<(String, bool), CompileError> {
        walk_arrow_chain(initial_class, initial_const, pos, |class, is_const| {
            Ok(self.find_method_in_class_for_receiver(class, "operator->", is_const))
        })
    }

    pub(in crate::sema) fn try_pseudo_destructor_call(
        &self,
        obj_ty: &Type,
        is_arrow: bool,
        member: &str,
        arg_count: usize,
        pos: ExprPos,
    ) -> Result<Option<Type>, CompileError> {
        let Some(raw_name) = member.strip_prefix('~') else {
            return Ok(None);
        };
        let clean = obj_ty.strip_reference().strip_const();
        let target_ty = if is_arrow {
            match clean {
                Type::Pointer(inner) => inner.strip_reference().strip_const(),
                _ => return Ok(None),
            }
        } else {
            clean
        };

        if !target_ty.is_scalar() {
            return Ok(None);
        }

        if arg_count > 0 {
            return Err(CompileError::new(
                "arguments to destructor are not allowed",
                pos.line,
                pos.col,
            ));
        }

        let name = raw_name.strip_prefix("::").unwrap_or(raw_name);
        let is_matching = self
            .resolve_destructor_type_name(name)
            .is_some_and(|ty| ty.strip_reference().strip_const() == target_ty);

        if !is_matching {
            return Err(CompileError::new(
                format!(
                    "the type of the object does not match the destructor name '~{}'",
                    name
                ),
                pos.line,
                pos.col,
            ));
        }

        Ok(Some(Type::Void))
    }

    /// Resolves the type-id spelling of a pseudo-destructor name such as
    /// `Node *` or `const unsigned long`, including pointer suffixes.
    fn resolve_destructor_type_name(&self, name: &str) -> Option<Type> {
        let mut rest = name.trim();
        let mut is_const = false;
        loop {
            let strip = |keyword: &str| {
                let after = rest.strip_prefix(keyword)?;
                match after.chars().next() {
                    Some(c) if c.is_alphanumeric() || c == '_' => None,
                    _ => Some(after.trim_start()),
                }
            };
            if let Some(stripped) = strip("const") {
                is_const = true;
                rest = stripped;
            } else if let Some(stripped) = strip("volatile") {
                rest = stripped;
            } else {
                break;
            }
        }
        let mut pointers = 0;
        while let Some(stripped) = rest.strip_suffix('*') {
            pointers += 1;
            rest = stripped.trim_end();
        }
        let mut ty = self
            .lookup_type_alias(rest)
            .or_else(|| Type::from_scalar_name(rest))
            .or_else(|| self.enum_types.get(rest).map(|_| self.enum_type(rest)))
            .or_else(|| {
                let qn = QualifiedName::new(rest);
                let std_name = qn.std_name();
                [qn.as_str(), qn.plain(), std_name.as_ref()]
                    .into_iter()
                    .find(|candidate| self.struct_layouts.contains_key(*candidate))
                    .map(|candidate| Type::Struct(candidate.to_string()))
            })?;
        if is_const {
            ty = Type::Const(Box::new(ty));
        }
        for _ in 0..pointers {
            ty = Type::Pointer(Box::new(ty));
        }
        Some(ty)
    }

    pub(in crate::sema) fn resolve_struct_destructor(
        &self,
        struct_name: &str,
        member: &mut String,
        pos: ExprPos,
    ) -> Result<Type, CompileError> {
        let name = &member[1..];
        let raw = name.strip_prefix("::").unwrap_or(name);
        let struct_qn = QualifiedName::new(struct_name);
        let short_struct = struct_qn.segments().last().unwrap_or(struct_name);
        let raw_qn = QualifiedName::new(raw);
        let is_valid = if raw_qn.matches(struct_qn) || raw == short_struct {
            true
        } else if let Some(target_ty) = self.type_aliases.get(raw) {
            let clean = target_ty.strip_reference().strip_const();
            if let Type::Struct(s) = clean {
                let alias_qn = QualifiedName::new(s);
                alias_qn.matches(struct_qn) || alias_qn.segments().last() == Some(short_struct)
            } else {
                false
            }
        } else {
            false
        };

        if !is_valid {
            return Err(CompileError::new(
                format!("No member named '{}' in struct '{}'", member, struct_name),
                pos.line,
                pos.col,
            ));
        }

        *member = format!("~{}", struct_name);
        Ok(Type::Void)
    }
}

fn walk_arrow_chain(
    initial_class: &str,
    initial_const: bool,
    pos: ExprPos,
    mut lookup: impl FnMut(&str, bool) -> Result<Option<FunctionSig>, CompileError>,
) -> Result<(String, bool), CompileError> {
    let mut current_class = initial_class.to_string();
    let mut current_const = initial_const;
    let mut visited: Vec<String> = Vec::new();
    loop {
        if visited.iter().any(|v| v == &current_class) {
            return Err(CompileError::new(
                format!("circular operator-> delegation on '{}'", current_class),
                pos.line,
                pos.col,
            ));
        }
        if visited.len() >= 128 {
            return Err(CompileError::new(
                "operator-> delegation nesting exceeds limit",
                pos.line,
                pos.col,
            ));
        }
        let Some(sig) = lookup(&current_class, current_const)? else {
            return Err(CompileError::new(
                "Arrow member access on non-pointer",
                pos.line,
                pos.col,
            ));
        };
        match next_arrow_step(&sig.return_type) {
            ArrowStep::Target(target, is_c) => return Ok((target, is_c)),
            ArrowStep::Next(next, is_c) => {
                visited.push(current_class);
                current_class = next;
                current_const = is_c;
            }
            ArrowStep::Invalid => {
                return Err(CompileError::new(
                    "operator-> must return a pointer to a struct or class",
                    pos.line,
                    pos.col,
                ));
            }
        }
    }
}

enum ArrowStep {
    Target(String, bool),
    Next(String, bool),
    Invalid,
}

fn next_arrow_step(ret: &Type) -> ArrowStep {
    let is_const = ret.is_const();
    let stripped = ret.strip_const();
    if let Type::Pointer(inner) = stripped {
        if let Type::Struct(target) = inner.strip_reference().strip_const() {
            return ArrowStep::Target(target.clone(), inner.strip_reference().is_const());
        }
    } else if let Type::Reference(inner) | Type::RvalueReference(inner) = stripped {
        let clean = inner.strip_const();
        if let Type::Pointer(ptr_inner) = clean {
            if let Type::Struct(target) = ptr_inner.strip_reference().strip_const() {
                return ArrowStep::Target(target.clone(), ptr_inner.strip_reference().is_const());
            }
        } else if let Type::Struct(next) = clean {
            return ArrowStep::Next(next.clone(), inner.is_const());
        }
    } else if let Type::Struct(next) = stripped {
        return ArrowStep::Next(next.clone(), is_const);
    }
    ArrowStep::Invalid
}
