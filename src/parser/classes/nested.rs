use super::parse::StructBody;
use crate::ast::template::TemplateParam;
use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_nested_struct_member(
        &mut self,
        body: &mut StructBody,
    ) -> Result<bool, CompileError> {
        if self.peek() == &TokenKind::KwTemplate {
            return self.parse_nested_template_struct(body);
        }
        if self.peek() != &TokenKind::KwStruct
            && self.peek() != &TokenKind::KwClass
            && !self.is_struct_after_alignas()
        {
            return Ok(false);
        }
        let decl = self.parse_nested_struct(body)?;
        body.nested_structs.push(decl);
        Ok(true)
    }

    fn parse_nested_template_struct(
        &mut self,
        body: &mut StructBody,
    ) -> Result<bool, CompileError> {
        let saved_pos = self.pos;
        let saved_splits = self.shr_splits.len();
        let t_tok = self.advance().clone();
        if self.peek() != &TokenKind::Lt {
            self.rollback_pos(saved_pos, saved_splits);
            return Ok(false);
        }
        self.advance();
        let params = match self.parse_template_params() {
            Ok(p) => p,
            Err(_) => {
                self.rollback_pos(saved_pos, saved_splits);
                return Ok(false);
            }
        };
        if self.peek() != &TokenKind::KwStruct
            && self.peek() != &TokenKind::KwClass
            && !self.is_struct_after_alignas()
        {
            self.active_type_params.pop();
            self.rollback_pos(saved_pos, saved_splits);
            return Ok(false);
        }
        let decl_res = self.parse_nested_struct(body);
        self.active_type_params.pop();
        let decl =
            self.finish_template_class(decl_res?, params, Vec::new(), (t_tok.line, t_tok.col))?;
        body.nested_structs.push(decl);
        Ok(true)
    }

    pub(in crate::parser) fn finish_template_class(
        &mut self,
        decl: Decl,
        params: Vec<TemplateParam>,
        friends: Vec<FunctionDecl>,
        (line, col): (usize, usize),
    ) -> Result<Decl, CompileError> {
        let Decl::StructDecl {
            name,
            is_class,
            is_final,
            base_classes,
            base_access,
            fields,
            methods,
            static_fields,
            private_members,
            nested_structs,
            static_asserts,
            friend_types,
            alignment,
            ..
        } = decl
        else {
            return Ok(decl);
        };

        if !name.contains('<') {
            crate::parser::templates::parameters::validate_primary_template_params(
                &params,
                "class template",
            )?;
        }

        self.register_template_name(&name);
        let pattern_args = self.struct_template_args.get(&name).cloned();
        let member_aliases = self
            .struct_member_aliases
            .get(&name)
            .cloned()
            .unwrap_or_default();
        let template_class = TemplateClass {
            name,
            pattern_args,
            is_class,
            is_final,
            base_classes,
            base_access,
            fields,
            methods,
            friends,
            friend_types,
            static_fields,
            private_members,
            nested_structs,
            member_aliases,
            static_asserts,
            alignment,
        };
        Ok(Decl::Template(TemplateDecl {
            params,
            namespace: self.current_namespace.join("::"),
            kind: TemplateKind::Class(template_class),
            line,
            col,
        }))
    }

    fn parse_nested_struct(&mut self, body: &mut StructBody) -> Result<Decl, CompileError> {
        let start = self.current().clone();
        let is_class = self.current().kind == TokenKind::KwClass;
        self.advance();
        let short_name = match self.advance().kind.clone() {
            TokenKind::Ident(id) => id,
            _ => {
                return Err(CompileError::new(
                    "Expected struct/class name",
                    self.current().line,
                    self.current().col,
                ));
            }
        };
        let is_final = if matches!(self.peek(), TokenKind::Ident(id) if id == "final") {
            self.advance();
            true
        } else {
            false
        };
        let full_name = format!("{}::{}", body.name, short_name);
        self.known_types.insert(full_name.clone());
        if body.is_private {
            body.private_members.push(short_name);
            body.private_members.push(full_name.clone());
        }

        if self.peek() == &TokenKind::Semi {
            self.advance();
            return Ok(
                StructBody::new(full_name, is_class, is_final, start.line, start.col)
                    .into_decl(Vec::new()),
            );
        }

        let base_classes = self.parse_base_classes(is_class)?;
        self.expect(TokenKind::LBrace)?;

        self.active_struct_scopes.push(full_name.clone());
        let mut inner_body =
            StructBody::new(full_name.clone(), is_class, is_final, start.line, start.col);
        while self.peek() != &TokenKind::RBrace && self.peek() != &TokenKind::Eof {
            self.parse_struct_member(&mut inner_body)?;
        }
        self.active_struct_scopes.pop();

        self.expect(TokenKind::RBrace)?;
        self.expect(TokenKind::Semi)?;
        for (fname, fty, _) in &inner_body.fields {
            self.member_types
                .insert(format!("{}::{}", full_name, fname), fty.clone());
            self.member_types
                .entry(fname.clone())
                .or_insert_with(|| fty.clone());
        }

        Ok(inner_body.into_decl(base_classes))
    }

    pub(in crate::parser) fn parse_struct_typedef(
        &mut self,
        body: &mut StructBody,
    ) -> Result<bool, CompileError> {
        if self.peek() == &TokenKind::KwTypedef {
            self.advance();
            let ty = self.parse_type()?;
            let tname = match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected typedef alias identifier",
                        self.current().line,
                        self.current().col,
                    ));
                }
            };
            self.expect(TokenKind::Semi)?;
            if body.is_private {
                body.private_members.push(tname.clone());
                body.private_members
                    .push(format!("{}::{}", body.name, tname));
            }
            self.register_member_alias(&body.name, tname, ty);
            return Ok(true);
        }
        Ok(false)
    }

    /// Handles `template<...> friend f(...)` and `template<...> using A = T;`
    /// inside a class body. Returns true when the member was consumed.
    pub(in crate::parser) fn parse_template_member_prefix(
        &mut self,
        body: &mut StructBody,
    ) -> Result<bool, CompileError> {
        if self.peek() != &TokenKind::KwTemplate {
            return Ok(false);
        }
        if let Some(end) = self.skip_template_angles(1)
            && !matches!(
                self.peek_ahead(end),
                TokenKind::KwFriend
                    | TokenKind::KwUsing
                    | TokenKind::KwStatic
                    | TokenKind::KwInline
                    | TokenKind::KwConstexpr
            )
        {
            return Ok(false);
        }
        let saved_pos = self.pos;
        let saved_splits = self.shr_splits.len();
        self.advance();
        self.expect(TokenKind::Lt)?;
        let params = self.parse_template_params()?;
        if self.peek() == &TokenKind::KwFriend {
            let result = self.parse_struct_friend(body, Some(&params));
            self.active_type_params.pop();
            result?;
            return Ok(true);
        }
        if self.peek() == &TokenKind::KwUsing {
            let result = self.parse_member_alias_template(body, params);
            self.active_type_params.pop();
            result?;
            return Ok(true);
        }
        if self.is_static_variable_template_ahead() {
            let line = self.current().line;
            let col = self.current().col;
            let result = self.parse_template_function(params, line, col);
            self.active_type_params.pop();
            let declarations = result?;
            if body.is_private {
                body.private_members
                    .extend(declarations.iter().filter_map(|decl| {
                        let Decl::Template(TemplateDecl {
                            kind: TemplateKind::Variable(name, ..),
                            ..
                        }) = decl
                        else {
                            return None;
                        };
                        Some(QualifiedName::new(name).class_short_name().to_string())
                    }));
            }
            body.nested_structs.extend(declarations);
            return Ok(true);
        }
        self.active_type_params.pop();
        self.rollback_pos(saved_pos, saved_splits);
        Ok(false)
    }

    fn is_static_variable_template_ahead(&mut self) -> bool {
        let start = self.pos;
        let splits = self.shr_splits.len();
        let mut is_static = false;
        while matches!(
            self.peek(),
            TokenKind::KwStatic | TokenKind::KwInline | TokenKind::KwConstexpr
        ) {
            is_static |= self.peek() == &TokenKind::KwStatic;
            self.advance();
        }
        let is_variable = is_static
            && self.is_type_start()
            && self
                .parse_specifier_type()
                .and_then(|ty| {
                    self.parse_declarator_prefix(&ty)?;
                    self.parse_qualified_name()?;
                    Ok(matches!(
                        self.peek(),
                        TokenKind::Lt
                            | TokenKind::Assign
                            | TokenKind::Semi
                            | TokenKind::LBrace
                            | TokenKind::LBracket
                    ))
                })
                .unwrap_or(false);
        self.rollback_pos(start, splits);
        is_variable
    }

    /// Parses `template <...> using name = type;` inside a class body. The
    /// declaration is kept as a nested template decl so sema can register it
    /// under both the uninstantiated and instantiated class names.
    pub(in crate::parser) fn parse_member_alias_template(
        &mut self,
        body: &mut StructBody,
        params: Vec<TemplateParam>,
    ) -> Result<(), CompileError> {
        crate::parser::templates::parameters::validate_primary_template_params(
            &params,
            "template alias",
        )?;
        let line = self.current().line;
        let col = self.current().col;
        self.expect(TokenKind::KwUsing)?;
        let alias = match self.advance().kind.clone() {
            TokenKind::Ident(id) => id,
            _ => {
                return Err(CompileError::new(
                    "Expected alias identifier in using",
                    self.current().line,
                    self.current().col,
                ));
            }
        };
        self.expect(TokenKind::Assign)?;
        let ty = self.parse_type_id()?;
        self.expect(TokenKind::Semi)?;
        if body.is_private {
            body.private_members.push(alias.clone());
        }
        let qualified = format!("{}::{}", body.name, alias);
        self.register_template_name(&qualified);
        body.nested_structs
            .push(Decl::Template(crate::ast::TemplateDecl {
                params,
                namespace: self.current_namespace.join("::"),
                kind: crate::ast::TemplateKind::Alias(qualified, ty),
                line,
                col,
            }));
        Ok(())
    }

    pub(in crate::parser) fn parse_struct_using(
        &mut self,
        body: &mut StructBody,
    ) -> Result<bool, CompileError> {
        if self.peek() == &TokenKind::KwUsing {
            self.advance();
            // `using Base::member;` / `using Base<T>::member;` brings base
            // names into scope; the current lookup already sees base methods.
            let rest: Vec<TokenKind> = self.tokens[self.pos..]
                .iter()
                .take_while(|t| t.kind != TokenKind::Semi && t.kind != TokenKind::Assign)
                .map(|t| t.kind.clone())
                .collect();
            if rest.contains(&TokenKind::ColonColon) {
                while self.peek() != &TokenKind::Semi && self.peek() != &TokenKind::Eof {
                    self.advance();
                }
                self.expect(TokenKind::Semi)?;
                return Ok(true);
            }
            let alias = match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected alias identifier in using",
                        self.current().line,
                        self.current().col,
                    ));
                }
            };
            if self.peek() == &TokenKind::Assign {
                self.advance();
                let ty = self.parse_type()?;
                if body.is_private {
                    body.private_members.push(alias.clone());
                    body.private_members
                        .push(format!("{}::{}", body.name, alias));
                }
                self.register_member_alias(&body.name, alias, ty);
            }
            self.expect(TokenKind::Semi)?;
            return Ok(true);
        }
        Ok(false)
    }

    pub(in crate::parser) fn parse_struct_access(
        &mut self,
        body: &mut StructBody,
    ) -> Result<bool, CompileError> {
        if self.peek() == &TokenKind::KwPublic {
            self.advance();
            self.expect(TokenKind::Colon)?;
            body.is_private = false;
            return Ok(true);
        }
        if matches!(self.peek(), TokenKind::KwPrivate | TokenKind::KwProtected) {
            self.advance();
            self.expect(TokenKind::Colon)?;
            body.is_private = true;
            return Ok(true);
        }
        Ok(false)
    }

    pub(in crate::parser) fn parse_struct_friend(
        &mut self,
        body: &mut StructBody,
        template_params: Option<&[TemplateParam]>,
    ) -> Result<bool, CompileError> {
        if self.peek() != &TokenKind::KwFriend {
            return Ok(false);
        }
        let start = self.current().clone();
        self.advance();
        // `friend class X;`, `friend struct S<T>;`: an elaborated-type-specifier.
        if matches!(self.peek(), TokenKind::KwClass | TokenKind::KwStruct) {
            self.advance();
            let saved = self.allow_unknown_types;
            self.allow_unknown_types = true;
            let ty = self.parse_type();
            self.allow_unknown_types = saved;
            let ty = ty?;
            self.expect(TokenKind::Semi)?;
            body.friend_types
                .push(class_friend_type(ty, template_params));
            return Ok(true);
        }
        if !self.is_type_start() {
            // Other non-function friends have no function body to emit.
            while self.peek() != &TokenKind::Semi && self.peek() != &TokenKind::Eof {
                self.advance();
            }
            if self.peek() == &TokenKind::Semi {
                self.advance();
            }
            return Ok(true);
        }
        let specifiers = self.parse_specifier_type()?;
        let return_type = self.parse_declarator_prefix(&specifiers)?;
        if self.peek() == &TokenKind::Semi {
            // `friend S<T>;` or `friend typename X::type;`: a type, not a function.
            self.advance();
            body.friend_types
                .push(class_friend_type(return_type, template_params));
            return Ok(true);
        }
        let name = match self.advance().kind.clone() {
            TokenKind::Ident(id) => id,
            TokenKind::KwOperator => self.parse_operator_name()?,
            _ => {
                return Err(CompileError::new(
                    "Expected friend function name",
                    self.current().line,
                    self.current().col,
                ));
            }
        };
        let mut func = self.parse_function_tail(name, return_type, start.line, start.col)?;
        if let Some(params) = template_params {
            func.template_params = params.to_vec();
        }
        body.friends.push(func);
        Ok(true)
    }
}

/// Classifies a parsed friend type. A friend declaration with its own template
/// parameters that names the template itself (`template <class> friend struct B;`)
/// befriends every specialization ([temp.friend]/3).
fn class_friend_type(ty: Type, template_params: Option<&[TemplateParam]>) -> FriendType {
    let Some(params) = template_params else {
        return FriendType::Type(ty);
    };
    match &ty {
        Type::Struct(name) if !name.contains('<') => FriendType::AllSpecializations(name.clone()),
        Type::TemplateInstance { name, args }
            if params
                .iter()
                .map(|p| Type::TypeParam(p.name.clone()))
                .eq(args.iter().cloned()) =>
        {
            FriendType::AllSpecializations(name.clone())
        }
        _ => FriendType::Type(ty),
    }
}

/// Emits friend functions before the class so their signatures are
/// registered by the time the class is processed.
pub(in crate::parser) fn emit_friends(
    mut body: super::parse::StructBody,
    bases: Vec<(String, BaseAccess)>,
) -> Vec<Decl> {
    let class_name = body.name.clone();
    let mut decls: Vec<Decl> = body
        .friends
        .drain(..)
        .map(|func| Decl::FriendFunction {
            class_name: class_name.clone(),
            func,
        })
        .collect();
    decls.push(body.into_decl(bases));
    decls
}
