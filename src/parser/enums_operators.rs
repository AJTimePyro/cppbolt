use super::*;

impl Parser {
    pub(super) fn parse_enum(&mut self) -> Result<Decl, CompileError> {
        self.advance();
        let is_scoped = if self.peek() == &TokenKind::KwClass || self.peek() == &TokenKind::KwStruct
        {
            self.advance();
            true
        } else {
            false
        };
        let name = match self.advance().kind.clone() {
            TokenKind::Ident(id) => id,
            _ => {
                return Err(CompileError::new(
                    "Expected enum name",
                    self.current().line,
                    self.current().col,
                ));
            }
        };
        if self.peek() == &TokenKind::Colon {
            self.advance();
            let _underlying = self.parse_type()?;
        }
        self.known_types.insert(name.clone());
        self.known_enums.insert(name.clone());

        self.expect(TokenKind::LBrace)?;
        let mut variants = Vec::new();
        let mut next_val = 0i64;

        while self.peek() != &TokenKind::RBrace && self.peek() != &TokenKind::Eof {
            let vname = match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected enum variant identifier",
                        self.current().line,
                        self.current().col,
                    ));
                }
            };

            let val = if self.peek() == &TokenKind::Assign {
                self.advance();
                let expr = self.parse_expr_prec(2)?;
                match expr {
                    Expr::IntLiteral(v, _) => v,
                    _ => {
                        return Err(CompileError::new(
                            "Enum variant value must be constant integer",
                            self.current().line,
                            self.current().col,
                        ));
                    }
                }
            } else {
                next_val
            };

            variants.push((vname, val));
            next_val = val + 1;

            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }

        self.expect(TokenKind::RBrace)?;
        self.expect(TokenKind::Semi)?;

        Ok(Decl::EnumDecl {
            name,
            is_scoped,
            variants,
        })
    }

    pub(super) fn parse_operator_name(&mut self) -> Result<String, CompileError> {
        let tok = self.advance().clone();
        let name = match tok.kind {
            TokenKind::Assign => "operator=",
            TokenKind::Plus => "operator+",
            TokenKind::Minus => "operator-",
            TokenKind::Star => "operator*",
            TokenKind::Slash => "operator/",
            TokenKind::Percent => "operator%",
            TokenKind::EqEq => "operator==",
            TokenKind::BangEq => "operator!=",
            TokenKind::Lt => "operator<",
            TokenKind::LtEq => "operator<=",
            TokenKind::Gt => "operator>",
            TokenKind::GtEq => "operator>=",
            TokenKind::Shl => "operator<<",
            TokenKind::Shr => "operator>>",
            TokenKind::LBracket => {
                self.expect(TokenKind::RBracket)?;
                "operator[]"
            }
            TokenKind::PlusAssign => "operator+=",
            TokenKind::MinusAssign => "operator-=",
            TokenKind::StarAssign => "operator*=",
            TokenKind::SlashAssign => "operator/=",
            TokenKind::PlusPlus => "operator++",
            TokenKind::MinusMinus => "operator--",
            TokenKind::Bang => "operator!",
            TokenKind::Tilde => "operator~",
            TokenKind::Amp => "operator&",
            TokenKind::Pipe => "operator|",
            TokenKind::Caret => "operator^",
            TokenKind::PercentAssign => "operator%=",
            TokenKind::PipeAssign => "operator|=",
            TokenKind::CaretAssign => "operator^=",
            TokenKind::Comma => "operator,",
            TokenKind::Arrow => "operator->",
            TokenKind::KwBool => "operator bool",
            TokenKind::LParen => {
                self.expect(TokenKind::RParen)?;
                "operator()"
            }
            TokenKind::KwNew => {
                if self.peek() == &TokenKind::LBracket {
                    self.advance();
                    self.expect(TokenKind::RBracket)?;
                    "operator new[]"
                } else {
                    "operator new"
                }
            }
            TokenKind::KwDelete => {
                if self.peek() == &TokenKind::LBracket {
                    self.advance();
                    self.expect(TokenKind::RBracket)?;
                    "operator delete[]"
                } else {
                    "operator delete"
                }
            }
            _ => {
                return Err(CompileError::new(
                    format!(
                        "Unsupported operator in operator overload: {}",
                        tok.kind.diagnostic_name()
                    ),
                    tok.line,
                    tok.col,
                ));
            }
        };
        Ok(name.to_string())
    }

    pub(super) fn is_conversion_operator_type_ahead(&self, offset: usize) -> bool {
        let tok = self.peek_ahead(offset);
        matches!(
            tok,
            TokenKind::KwInt
                | TokenKind::KwLong
                | TokenKind::KwChar
                | TokenKind::KwBool
                | TokenKind::KwFloat
                | TokenKind::KwDouble
                | TokenKind::KwUnsigned
                | TokenKind::KwSigned
                | TokenKind::KwShort
                | TokenKind::KwVoid
                | TokenKind::KwConst
                | TokenKind::KwAuto
                | TokenKind::KwDecltype
                | TokenKind::ColonColon
        ) || matches!(
            tok,
            TokenKind::Ident(id)
                if self.known_types.contains(id)
                    || self.type_aliases.contains_key(id)
                    || self.is_known_template(id)
                    || self.is_active_type_param(id)
                    || self.peek_ahead(offset + 1) == &TokenKind::ColonColon
        )
    }

    pub(super) fn parse_operator_or_conversion_name(&mut self) -> Result<String, CompileError> {
        if self.is_conversion_operator_type_ahead(0) {
            let target_type = self.parse_type()?;
            return Ok(format!("operator {}", target_type.to_c_type()));
        }
        self.parse_operator_name()
    }

    pub(super) fn parse_qualified_name(&mut self) -> Result<String, CompileError> {
        let name = if self.peek() == &TokenKind::ColonColon {
            self.advance();
            match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected identifier after '::'",
                        self.current().line,
                        self.current().col,
                    ));
                }
            }
        } else {
            match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected identifier",
                        self.current().line,
                        self.current().col,
                    ));
                }
            }
        };

        let name = self.parse_qualified_tail(name, None)?;
        Ok(self.normalize_std_name(name))
    }

    pub(super) fn normalize_std_name(&self, name: String) -> String {
        let q = QualifiedName::new(&name);
        if q.in_std() {
            let plain = q.plain();
            if let Some(head) = plain.split("::").next() {
                let head_base = head.split('<').next().unwrap_or(head);
                let is_namespace_like = !self.known_types.contains(head_base)
                    && !self.known_templates.contains(head_base)
                    && !self.is_active_type_param(head_base)
                    && !self.type_aliases.contains_key(head_base);
                if is_namespace_like && plain.contains("::") {
                    return name;
                }
            }
            if !plain.contains("::")
                && self.std_plain_type_names.contains(plain)
                && self.global_plain_type_names.contains(plain)
            {
                return name;
            }
            if !plain.contains("::")
                && !self.current_namespace.is_empty()
                && self.current_namespace != ["std"]
            {
                return name;
            }
            if self.preserve_std_unknown_types
                && self.allow_unknown_types
                && !self.known_types.contains(plain)
                && !self.known_templates.contains(plain)
            {
                return name;
            }
        }
        q.plain().to_string()
    }
}
