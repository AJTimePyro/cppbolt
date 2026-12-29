pub(in crate::parser) use super::body::StructBody;
use super::deferred::{DeferredRegion, DeferredTarget, PendingTarget};
use super::member::wrap_align;
use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_struct(&mut self) -> Result<Vec<Decl>, CompileError> {
        let mut struct_align = None;
        if self.peek() == &TokenKind::KwAlignas {
            let spec = self.parse_alignas_spec()?;
            struct_align = Some(spec.wrap_type(Type::Void));
        }
        let start = self.current().clone();
        let (name, is_class, is_final) = self.parse_struct_name(&mut struct_align)?;
        if !self.active_type_params.is_empty() {
            self.register_template_name(&name);
        }
        if self.peek() == &TokenKind::Semi {
            self.advance();
            let mut body = StructBody::new(name.clone(), is_class, is_final, start.line, start.col);
            body.alignment = struct_align;
            body.is_forward = true;
            return Ok(super::friend_hoist::emit_friends(body, Vec::new()));
        }
        let base_classes = self.parse_base_classes(is_class)?;
        self.struct_bases.insert(
            name.clone(),
            base_classes.iter().map(|(n, ..)| n.clone()).collect(),
        );
        self.propagate_base_member_names(&base_classes, &name);
        self.expect(TokenKind::LBrace)?;

        self.active_struct_scopes.push(name.clone());
        let mut body = StructBody::new(name.clone(), is_class, is_final, start.line, start.col);
        body.alignment = struct_align;
        self.parse_class_body_members(&mut body)?;
        self.active_struct_scopes.pop();

        self.expect(TokenKind::RBrace)?;
        self.expect(TokenKind::Semi)?;
        for (fname, fty, _) in &body.fields {
            self.member_types
                .insert(format!("{}::{}", name, fname), fty.clone());
            self.member_types
                .entry(fname.clone())
                .or_insert_with(|| fty.clone());
        }
        let mut decls = super::friend_hoist::emit_friends(body, base_classes);
        super::friend_hoist::hoist_nested_friends(&mut decls);
        Ok(decls)
    }

    fn parse_struct_name(
        &mut self,
        struct_align: &mut Option<Type>,
    ) -> Result<(String, bool, bool), CompileError> {
        let is_class = self.current().kind == TokenKind::KwClass;
        self.advance();
        if self.peek() == &TokenKind::KwAlignas {
            let spec = self.parse_alignas_spec()?;
            *struct_align = Some(spec.wrap_type(Type::Void));
        }
        let mut name = match self.advance().kind.clone() {
            TokenKind::Ident(id) => id,
            _ => {
                return Err(CompileError::new(
                    "Expected struct/class name",
                    self.current().line,
                    self.current().col,
                ));
            }
        };
        name = self.qualify_name(name);
        if self.peek() == &TokenKind::Lt {
            let args = self.append_template_args(&mut name)?;
            self.struct_template_args.insert(name.clone(), args);
        }
        // A nested class can be defined out of class: `struct A::N { ... };`.
        name = self.parse_qualified_tail(name, None)?;
        let is_final = if matches!(self.peek(), TokenKind::Ident(id) if id == "final") {
            self.advance();
            true
        } else {
            false
        };
        self.known_types.insert(name.clone());
        if let Some(short) = name.split("::").last() {
            self.known_types.insert(short.to_string());
        }
        let qualified = QualifiedName::new(&name);
        if qualified.is_global() {
            self.global_plain_type_names.insert(name.clone());
            self.known_types.insert(qualified.std_name().into_owned());
        } else if qualified.in_std() {
            let plain = qualified.plain().to_string();
            if !plain.contains("::") {
                self.std_plain_type_names.insert(plain.clone());
            }
            self.known_types.insert(plain);
        }
        Ok((name, is_class, is_final))
    }

    pub(in crate::parser) fn parse_struct_member(
        &mut self,
        body: &mut StructBody,
    ) -> Result<(), CompileError> {
        let methods_before = body.methods.len();
        let result = self.parse_struct_member_inner(body);
        let friend_target = self.pending_friend.take();
        if let Some((start, type_params)) = self.pending_deferred.take() {
            let target = match friend_target {
                Some(index) => DeferredTarget::FriendBody(index),
                None => DeferredTarget::MethodBody(body.methods.len().saturating_sub(1)),
            };
            body.deferred.push(DeferredRegion {
                target,
                start,
                type_params,
                struct_scopes: self.active_struct_scopes.clone(),
            });
        }
        if body.methods.len() > methods_before || friend_target.is_some() {
            let method = body.methods.len().saturating_sub(1);
            for pending in std::mem::take(&mut self.pending_regions) {
                let target = match pending.target {
                    PendingTarget::ParamDefault(param) => match friend_target {
                        Some(friend) => DeferredTarget::FriendDefault(friend, param),
                        None => DeferredTarget::ParamDefault(method, param),
                    },
                    PendingTarget::Noexcept => match friend_target {
                        Some(friend) => DeferredTarget::FriendNoexcept(friend),
                        None => DeferredTarget::Noexcept(method),
                    },
                    PendingTarget::MemInit(init, is_brace) => {
                        DeferredTarget::MemInit(method, init, is_brace)
                    }
                };
                body.deferred.push(DeferredRegion {
                    target,
                    start: pending.start,
                    type_params: pending.type_params,
                    struct_scopes: self.active_struct_scopes.clone(),
                });
            }
        } else {
            self.pending_regions.clear();
        }
        result
    }

    fn parse_struct_member_inner(&mut self, body: &mut StructBody) -> Result<(), CompileError> {
        if self.parse_struct_access(body)? {
            return Ok(());
        }

        if self.parse_template_member_prefix(body)? {
            return Ok(());
        }

        if self.parse_struct_friend(body, None)? {
            return Ok(());
        }
        if self.parse_nested_struct_member(body)? {
            return Ok(());
        }
        if self.peek() == &TokenKind::KwEnum {
            let decl = self.parse_enum()?;
            body.nested_structs.push(decl);
            return Ok(());
        }
        if self.parse_struct_typedef(body)? {
            return Ok(());
        }
        if self.parse_struct_using(body)? {
            return Ok(());
        }
        if self.peek() == &TokenKind::KwStaticAssert {
            return self.parse_struct_static_assert(body);
        }

        let template_params = if self.peek() == &TokenKind::KwTemplate {
            self.advance();
            self.expect(TokenKind::Lt)?;
            let params = self.parse_template_params()?;
            Some(params)
        } else {
            None
        };

        let initial_methods_len = body.methods.len();
        let res = self.parse_struct_member_tail(body);
        if let Some(params) = template_params {
            self.active_type_params.pop();
            if body.methods.len() > initial_methods_len
                && let Some(last) = body.methods.last_mut()
            {
                if last.is_virtual {
                    return Err(CompileError::new(
                        "virtual member function templates are not supported",
                        last.line,
                        last.col,
                    ));
                }
                last.template_params = params;
            }
            if res.is_ok()
                && body.methods.len() > initial_methods_len
                && let Some(last) = body.methods.last()
            {
                self.known_call_templates
                    .insert(format!("{}::{}", body.name, last.name));
                self.known_call_templates.insert(last.name.clone());
            }
        }
        res
    }

    fn parse_struct_member_tail(&mut self, body: &mut StructBody) -> Result<(), CompileError> {
        self.skip_cxx_attributes()?;
        let mut is_explicit = false;
        let mut is_constexpr = false;
        let mut is_mutable = false;
        let mut pending_align: Option<Type> = None;
        loop {
            match self.peek() {
                TokenKind::KwExplicit => {
                    is_explicit = true;
                    self.advance();
                }
                TokenKind::KwConstexpr => {
                    is_constexpr = true;
                    self.advance();
                }
                TokenKind::KwInline => {
                    self.advance();
                }
                TokenKind::Ident(id) if id == "mutable" => {
                    is_mutable = true;
                    self.advance();
                }
                TokenKind::KwAlignas => {
                    let align = self.parse_alignas_spec()?.wrap_type(Type::Void);
                    pending_align = Some(match pending_align.take() {
                        Some(inner) => wrap_align(align, inner),
                        None => align,
                    });
                }
                _ => break,
            }
        }

        let before = body.methods.len();
        let start_tok = self.current().clone();
        let mut is_virtual = false;
        let mut is_static = false;

        if self.peek() == &TokenKind::KwVirtual {
            self.advance();
            is_virtual = true;
        }
        if self.peek() == &TokenKind::KwStatic {
            self.advance();
            is_static = true;
        }
        // Specifiers may follow `static`, as in `static constexpr int get()`.
        while matches!(self.peek(), TokenKind::KwConstexpr | TokenKind::KwInline) {
            if self.peek() == &TokenKind::KwConstexpr {
                is_constexpr = true;
            }
            self.advance();
        }

        if self.parse_struct_special_member(body, &start_tok, is_virtual, is_static, is_explicit)? {
            super::member_initializers::mark_constexpr_method(body, before, is_constexpr);
            return Ok(());
        }

        let mods = MemberMods {
            is_virtual,
            is_static,
            is_explicit,
            is_constexpr,
            is_mutable,
        };
        let result = self.parse_struct_function_or_field(body, start_tok, mods, pending_align);
        super::member_initializers::mark_constexpr_method(body, before, is_constexpr);
        result
    }
}
impl Parser {
    /// Parses the conversion operator, destructor, and constructor forms of a
    /// class member. Returns `true` when one of them was parsed.
    fn parse_struct_special_member(
        &mut self,
        body: &mut StructBody,
        start_tok: &Token,
        is_virtual: bool,
        is_static: bool,
        is_explicit: bool,
    ) -> Result<bool, CompileError> {
        if self.parse_struct_conversion_operator(
            body,
            start_tok,
            is_virtual,
            is_static,
            is_explicit,
        )? {
            return Ok(true);
        }

        if self.peek() == &TokenKind::Tilde {
            self.advance();
            let dname = match self.advance().kind.clone() {
                TokenKind::Ident(id) => format!("~{}", id),
                _ => {
                    return Err(CompileError::new(
                        "Expected destructor name after ~",
                        start_tok.line,
                        start_tok.col,
                    ));
                }
            };
            let mut dtor =
                self.parse_function_tail(dname, Type::Void, start_tok.line, start_tok.col)?;
            dtor.is_virtual |= is_virtual;
            body.record_non_public(dtor.name.clone());
            body.methods.push(dtor);
            return Ok(true);
        }

        let short_name = QualifiedName::new(&body.name).class_short_name();
        if let TokenKind::Ident(id) = self.peek()
            && id == short_name
            && self.peek_ahead(1) == &TokenKind::LParen
        {
            self.advance();
            let mut ctor = self.parse_function_tail(
                short_name.to_string(),
                Type::Void,
                start_tok.line,
                start_tok.col,
            )?;
            ctor.is_virtual |= is_virtual;
            ctor.is_explicit = is_explicit;
            let ctor_keys = crate::ast::decl::ctor_access_keys(
                short_name,
                &ctor.params,
                body.is_private,
                ctor.is_explicit,
            );
            if body.is_protected && body.is_private {
                body.protected_members.extend(ctor_keys.iter().cloned());
            }
            body.private_members.extend(ctor_keys);
            if body.is_private {
                body.record_non_public(format!("__ctor@{}:{}", ctor.line, ctor.col));
            }
            body.methods.push(ctor);
            return Ok(true);
        }

        Ok(false)
    }

    fn parse_struct_conversion_operator(
        &mut self,
        body: &mut StructBody,
        start_tok: &Token,
        is_virtual: bool,
        is_static: bool,
        is_explicit: bool,
    ) -> Result<bool, CompileError> {
        if self.peek() != &TokenKind::KwOperator || !self.is_conversion_operator_type_ahead(1) {
            return Ok(false);
        }
        self.advance();
        let target_type = self.parse_type()?;
        let fname = format!("operator {}", target_type.to_c_type());
        let mut func =
            self.parse_function_tail(fname.clone(), target_type, start_tok.line, start_tok.col)?;
        func.is_virtual |= is_virtual;
        func.is_static = is_static;
        func.is_explicit = is_explicit;
        body.record_non_public(fname);
        body.methods.push(func);
        Ok(true)
    }

    fn parse_struct_function_or_field(
        &mut self,
        body: &mut StructBody,
        start_tok: Token,
        mut mods: MemberMods,
        pending_align: Option<Type>,
    ) -> Result<(), CompileError> {
        let _leniency = self.enter_typename_leniency();
        if self.is_type_start() {
            let mut specifiers = self.parse_specifier_type()?;
            if let Some(align) = pending_align {
                specifiers = wrap_align(align, specifiers);
            }
            // Specifiers may follow the type, as in `bool static m()`.
            while matches!(
                self.peek(),
                TokenKind::KwStatic | TokenKind::KwInline | TokenKind::KwVirtual
            ) {
                if self.peek() == &TokenKind::KwStatic {
                    mods.is_static = true;
                } else if self.peek() == &TokenKind::KwVirtual {
                    mods.is_virtual = true;
                }
                self.advance();
            }
            let (ty, fname, is_fn_pointer_field) = self.parse_member_declarator(&specifiers)?;

            // A parameter list after the name marks a member function;
            // otherwise this is a field declaration.
            if !is_fn_pointer_field && self.peek() == &TokenKind::LParen {
                let mut func =
                    self.parse_function_tail(fname.clone(), ty, start_tok.line, start_tok.col)?;
                func.is_virtual |= mods.is_virtual;
                let is_alloc = matches!(
                    fname.as_str(),
                    "operator new" | "operator new[]" | "operator delete" | "operator delete[]"
                );
                func.is_static = mods.is_static || is_alloc;
                func.is_explicit = mods.is_explicit;
                if mods.is_mutable {
                    return Err(CompileError::new(
                        "mutable is only allowed on non-static data members",
                        start_tok.line,
                        start_tok.col,
                    ));
                }
                body.record_non_public(fname);
                body.methods.push(func);
            } else {
                self.parse_struct_field(body, fname, &ty, &specifiers, mods)?;
            }
        } else {
            return Err(CompileError::new(
                "Unexpected token in struct body",
                self.current().line,
                self.current().col,
            ));
        }
        Ok(())
    }
}
