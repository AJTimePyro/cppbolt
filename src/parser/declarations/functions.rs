//! Parsing of function declarations.

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_function_tail(
        &mut self,
        name: String,
        return_type: Type,
        line: usize,
        col: usize,
    ) -> Result<FunctionDecl, CompileError> {
        // [basic.lookup.unqual]/8: after the declarator-id, names in an
        // out-of-line member definition are looked up in the class scope.
        let scopes = match name.rsplit_once("::") {
            Some((owner, _)) => self.out_of_line_owner_scopes(owner),
            None => Vec::new(),
        };
        let pushed = scopes.len();
        self.active_struct_scopes.extend(scopes);
        let result = self.parse_function_tail_scoped(name, return_type, line, col);
        self.active_struct_scopes
            .truncate(self.active_struct_scopes.len() - pushed);
        result
    }

    /// Class-scope prefixes of an out-of-line owner, outermost first.
    fn out_of_line_owner_scopes(&self, owner: &str) -> Vec<String> {
        let mut scopes = Vec::new();
        let mut prefix = String::new();
        for part in QualifiedName::new(owner.trim_start_matches("::")).segments() {
            if !prefix.is_empty() {
                prefix.push_str("::");
            }
            prefix.push_str(part);
            scopes.extend(self.resolve_class_scope_prefix(&prefix));
        }
        scopes
    }

    /// Every spelling of an owner prefix that names a known class: as
    /// written, with template arguments stripped, and qualified by the
    /// enclosing namespace. Later candidates are more qualified, and
    /// `resolve_active_struct_scope_type` searches the pushed scopes in
    /// reverse, so the most qualified match wins.
    fn resolve_class_scope_prefix(&self, prefix: &str) -> Vec<String> {
        let plain = strip_template_arguments(prefix);
        let mut candidates = vec![prefix.to_string(), plain.clone()];
        if !self.current_namespace.is_empty() {
            let ns = self.current_namespace.join("::");
            candidates.push(format!("{ns}::{prefix}"));
            candidates.push(format!("{ns}::{plain}"));
        }
        let mut found = Vec::new();
        for candidate in candidates {
            if self.class_scope_exists(&candidate) && !found.contains(&candidate) {
                found.push(candidate);
            }
        }
        found
    }

    fn class_scope_exists(&self, name: &str) -> bool {
        self.struct_member_aliases.contains_key(name)
            || self.known_types.contains(name)
            || self.type_aliases.keys().any(|key| {
                key.strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with("::"))
            })
    }

    fn parse_function_tail_scoped(
        &mut self,
        name: String,
        return_type: Type,
        line: usize,
        col: usize,
    ) -> Result<FunctionDecl, CompileError> {
        self.expect(TokenKind::LParen)?;
        let (params, is_variadic) = self.parse_function_params_with_variadic()?;
        let (mut quals, noexcept_expr, has_exception_spec) = self.parse_function_qualifiers()?;
        quals.is_variadic = is_variadic;
        if !has_exception_spec && (name.starts_with('~') || name.contains("::~")) {
            quals.is_noexcept = true;
        }
        let return_type = if self.peek() == &TokenKind::Arrow {
            self.advance();
            self.parse_type()?
        } else {
            return_type
        };
        let is_virtual = quals.is_override;
        let function_try = self.peek() == &TokenKind::KwTry;
        let ctor_initializers = self.parse_ctor_initializers()?;
        self.scoped_locals
            .push(params.iter().map(|p| p.name.clone()).collect());
        let body_result = if function_try {
            self.parse_try_body_and_catches(line, col)
                .map(|b| (Some(b), false, false, false))
        } else {
            self.parse_function_body(line, col)
        };
        self.scoped_locals.pop();
        let (body, is_pure_virtual, is_deleted, is_defaulted) = body_result?;
        if is_defaulted {
            quals.is_defaulted = true;
        }
        if is_deleted {
            quals.is_deleted = true;
            let key = if crate::ast::decl::is_copy_ctor(&name, &params) {
                crate::name::copy_ctor_key(&name)
            } else if crate::ast::decl::is_move_ctor(&name, &params) {
                crate::name::move_ctor_key(&name)
            } else {
                name.clone()
            };
            self.deleted_functions.push(key);
        }

        Ok(FunctionDecl {
            qualifiers: quals,
            name,
            return_type,
            params,
            body,
            is_virtual,
            is_pure_virtual,
            is_const: quals.is_const,
            is_explicit: false,
            ref_qualifier: quals.ref_qualifier,
            is_static: false,
            ctor_initializers,
            template_params: Vec::new(),
            noexcept_expr,
            substituted_noexcept_expr: None,
            line,
            col,
        })
    }

    pub(in crate::parser) fn parse_function_params_with_variadic(
        &mut self,
    ) -> Result<(Vec<Param>, bool), CompileError> {
        let mut params = Vec::new();
        let mut is_variadic = false;

        while self.peek() != &TokenKind::RParen && self.peek() != &TokenKind::Eof {
            if self.peek() == &TokenKind::Ellipsis {
                self.advance();
                is_variadic = true;
                break;
            }
            self.skip_cxx_attributes()?;
            self.current_param_index = params.len();
            params.push(self.parse_single_function_param()?);
            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else if self.peek() != &TokenKind::Ellipsis {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        if params.len() == 1 && params[0].ty == Type::Void && params[0].name.is_empty() {
            params.clear();
        }
        Ok((params, is_variadic))
    }
    fn parse_single_function_param(&mut self) -> Result<Param, CompileError> {
        let base_type = self.parse_type()?;
        let is_pack = if self.peek() == &TokenKind::Ellipsis {
            self.advance();
            true
        } else {
            false
        };
        let (ptype, pname) = if self.is_function_pointer_declarator_ahead() {
            self.parse_function_pointer_declarator(base_type, None)?
        } else {
            let name = if let TokenKind::Ident(id) = self.peek().clone() {
                self.advance();
                id
            } else {
                String::new()
            };
            let ptype = if self.peek() == &TokenKind::LBracket {
                let arr_type = self.parse_array_suffix(base_type)?;
                match arr_type {
                    Type::Array(inner, _) => Type::Pointer(inner),
                    other => other,
                }
            } else {
                base_type
            };
            (ptype, name)
        };

        let default_val = if self.peek() == &TokenKind::Assign {
            if is_pack {
                return Err(CompileError::new(
                    "parameter pack cannot have a default argument",
                    self.current().line,
                    self.current().col,
                ));
            }
            self.advance();
            if self.defer_param_default() {
                None
            } else {
                Some(self.parse_expr_prec(2)?)
            }
        } else {
            None
        };

        Ok(Param {
            name: pname,
            ty: ptype,
            default_val,
            is_pack,
        })
    }

    pub(in crate::parser) fn is_member_pointer_prefix_ahead_from(&self, mut offset: usize) -> bool {
        if self.peek_ahead(offset) == &TokenKind::ColonColon {
            offset += 1;
        }
        match self.peek_ahead(offset) {
            TokenKind::Ident(_) => offset += 1,
            _ => return false,
        }
        while self.peek_ahead(offset) == &TokenKind::ColonColon {
            offset += 1;
            if self.peek_ahead(offset) == &TokenKind::Star {
                return true;
            }
            match self.peek_ahead(offset) {
                TokenKind::Ident(_) => offset += 1,
                _ => return false,
            }
        }
        false
    }

    pub(in crate::parser) fn parse_member_pointer_class_prefix(
        &mut self,
    ) -> Result<String, CompileError> {
        let mut class_name = String::new();
        if self.peek() == &TokenKind::ColonColon {
            self.advance();
            class_name.push_str("::");
        }
        match &self.advance().kind {
            TokenKind::Ident(id) => class_name.push_str(id),
            _ => {
                return Err(CompileError::new(
                    "Expected class name in member pointer",
                    self.current().line,
                    self.current().col,
                ));
            }
        }
        while self.peek() == &TokenKind::ColonColon && self.peek_ahead(1) != &TokenKind::Star {
            self.advance();
            match &self.advance().kind {
                TokenKind::Ident(sub) => {
                    class_name.push_str("::");
                    class_name.push_str(sub);
                }
                _ => {
                    return Err(CompileError::new(
                        "Expected identifier in qualified class name",
                        self.current().line,
                        self.current().col,
                    ));
                }
            }
        }
        self.expect(TokenKind::ColonColon)?;
        self.expect(TokenKind::Star)?;
        Ok(self.qualify_known_name(&class_name, &self.known_types))
    }

    pub(in crate::parser) fn parse_function_qualifiers(
        &mut self,
    ) -> Result<(FunctionQualifiers, Option<Expr>, bool), CompileError> {
        let mut quals = FunctionQualifiers::default();
        let mut noexcept_expr = None;
        let mut has_exception_spec = false;
        while matches!(
            self.peek(),
            TokenKind::KwConst
                | TokenKind::KwOverride
                | TokenKind::Amp
                | TokenKind::AndAnd
                | TokenKind::KwThrow
                | TokenKind::KwNoexcept
        ) || matches!(self.peek(), TokenKind::Ident(id) if id == "noexcept" || id == "volatile" || id == "final")
        {
            match self.peek().clone() {
                TokenKind::KwConst => {
                    self.advance();
                    quals.is_const = true;
                }
                TokenKind::Amp => {
                    self.advance();
                    quals.ref_qualifier = RefQualifier::LValue;
                }
                TokenKind::AndAnd => {
                    self.advance();
                    quals.ref_qualifier = RefQualifier::RValue;
                }
                TokenKind::KwOverride => {
                    self.advance();
                    quals.is_override = true;
                }
                TokenKind::Ident(id) if id == "volatile" => {
                    self.advance();
                    quals.is_volatile = true;
                }
                TokenKind::Ident(id) if id == "final" => {
                    self.advance();
                    quals.is_final = true;
                }
                TokenKind::KwThrow | TokenKind::KwNoexcept | TokenKind::Ident(_) => {
                    let (is_noexcept, value, expr_opt) = self.parse_exception_spec()?;
                    has_exception_spec = true;
                    if is_noexcept {
                        quals.is_noexcept = value;
                    }
                    if expr_opt.is_some() {
                        noexcept_expr = expr_opt;
                    }
                }
                _ => break,
            }
        }

        Ok((quals, noexcept_expr, has_exception_spec))
    }

    fn parse_exception_spec(&mut self) -> Result<(bool, bool, Option<Expr>), CompileError> {
        let is_noexcept = match self.peek() {
            TokenKind::KwNoexcept => true,
            TokenKind::Ident(id) => id == "noexcept",
            _ => false,
        };
        let is_throw = matches!(self.peek(), TokenKind::KwThrow);
        self.advance();
        let mut value = true;
        let mut noexcept_expr = None;
        if self.peek() == &TokenKind::LParen {
            if !is_throw && self.defer_noexcept_spec() {
                return Ok((is_noexcept, false, None));
            }
            self.advance();
            if is_throw {
                while self.peek() != &TokenKind::RParen && self.peek() != &TokenKind::Eof {
                    self.advance();
                }
            } else if self.peek() != &TokenKind::RParen {
                let expr = self.parse_expr()?;
                match crate::sema::constexpr::eval::eval_integral_constexpr(&expr, None) {
                    Ok(v) => value = v != 0,
                    Err(_) => {
                        value = false;
                        noexcept_expr = Some(expr);
                    }
                }
            }
            self.expect(TokenKind::RParen)?;
        }
        Ok((is_noexcept, value, noexcept_expr))
    }

    pub(in crate::parser) fn parse_ctor_initializers(
        &mut self,
    ) -> Result<Vec<(String, Vec<Expr>, bool)>, CompileError> {
        // A function-try-block puts `try` before the member initializer list.
        if self.peek() == &TokenKind::KwTry {
            self.advance();
        }
        let mut ctor_initializers = Vec::new();
        if self.peek() == &TokenKind::Colon {
            self.advance();
            loop {
                let mut iname = match self.advance().kind.clone() {
                    TokenKind::Ident(id) => id,
                    _ => {
                        return Err(CompileError::new(
                            "Expected member name in initializer list",
                            self.current().line,
                            self.current().col,
                        ));
                    }
                };
                while self.peek() == &TokenKind::ColonColon {
                    self.advance();
                    if let TokenKind::Ident(ref sub) = self.advance().kind {
                        iname = format!("{}::{}", iname, sub);
                    }
                }
                if self.peek() == &TokenKind::Lt {
                    self.append_template_args(&mut iname)?;
                }
                let is_brace = self.peek() == &TokenKind::LBrace;
                let args = if self.defer_member_body()
                    && matches!(self.peek(), TokenKind::LBrace | TokenKind::LParen)
                {
                    let start = self.pos;
                    self.record_pending(
                        super::super::classes::deferred::PendingTarget::MemInit(
                            ctor_initializers.len(),
                            is_brace,
                        ),
                        start,
                    );
                    let end = self.delimiter_ends.get(start).copied().unwrap_or(start);
                    self.pos = end + 1;
                    Vec::new()
                } else if self.peek() == &TokenKind::LBrace {
                    self.parse_brace_expr_list()?.0
                } else {
                    self.expect(TokenKind::LParen)?;
                    self.parse_paren_expr_list()?
                };
                if self.peek() == &TokenKind::Ellipsis {
                    self.advance();
                    iname.push_str("...");
                }
                ctor_initializers.push((iname, args, is_brace));
                if self.peek() == &TokenKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        Ok(ctor_initializers)
    }

    pub(in crate::parser) fn parse_function_body(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<(Option<Stmt>, bool, bool, bool), CompileError> {
        let (mut is_pure_virtual, mut is_deleted, mut is_defaulted) = (false, false, false);
        let body = if self.peek() == &TokenKind::Assign {
            self.advance();
            match self.advance().kind {
                TokenKind::IntLiteral(0, _) => is_pure_virtual = true,
                TokenKind::KwDelete => is_deleted = true,
                TokenKind::KwDefault => is_defaulted = true,
                _ => {
                    return Err(CompileError::new(
                        "Expected 0, 'delete', or 'default' after '=' in function declaration",
                        line,
                        col,
                    ));
                }
            }
            self.expect(TokenKind::Semi)?;
            None
        } else if self.peek() == &TokenKind::LBrace {
            if self.defer_braced_body() {
                None
            } else {
                Some(self.parse_compound_stmt()?)
            }
        } else {
            self.expect(TokenKind::Semi)?;
            None
        };

        Ok((body, is_pure_virtual, is_deleted, is_defaulted))
    }
}

fn strip_template_arguments(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for c in name.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}
