//! Function and member pointer declarator parsing.

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn is_function_pointer_declarator_ahead(&self) -> bool {
        self.peek() == &TokenKind::LParen
            && (self.peek_ahead(1) == &TokenKind::Star
                || self.peek_ahead(1) == &TokenKind::Amp
                || self.peek_ahead(1) == &TokenKind::AndAnd
                || self.is_member_pointer_prefix_ahead_from(1))
    }

    /// Parses `(*name)(args)` or `(Class::*name)(args)` after the base type of a function pointer and
    /// returns the pointer-to-function type together with the name.
    ///
    /// `name_error` is the diagnostic for a missing name; `None` accepts an
    /// unnamed declarator, as in a function-pointer parameter.
    /// Parses the parameter list of a function-pointer type-id (already
    /// positioned at the opening `(`) and reports whether it ends in `...`.
    fn parse_abstract_fn_params(&mut self) -> Result<(Vec<Type>, bool), CompileError> {
        self.advance();
        let mut fn_params = Vec::new();
        let mut is_variadic = false;
        while self.peek() != &TokenKind::RParen && self.peek() != &TokenKind::Eof {
            if self.peek() == &TokenKind::Ellipsis {
                self.advance();
                is_variadic = true;
                break;
            }
            let mut pt = self.parse_type()?;
            if self.peek() == &TokenKind::Ellipsis {
                self.advance();
                pt = Type::PackExpansion(Box::new(pt));
            }
            fn_params.push(pt);
            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        Ok((fn_params, is_variadic))
    }

    fn parse_declarator_ident(&mut self, name_error: Option<&str>) -> Result<String, CompileError> {
        match name_error {
            Some(message) => match self.advance().kind.clone() {
                TokenKind::Ident(id) => Ok(id),
                _ => Err(CompileError::new(
                    message,
                    self.current().line,
                    self.current().col,
                )),
            },
            None => {
                if let TokenKind::Ident(id) = self.peek().clone() {
                    self.advance();
                    Ok(id)
                } else {
                    Ok(String::new())
                }
            }
        }
    }

    pub(in crate::parser) fn parse_function_pointer_declarator(
        &mut self,
        base_type: Type,
        name_error: Option<&str>,
    ) -> Result<(Type, String), CompileError> {
        self.advance();
        let mut reference = None;
        let class_name = if self.is_member_pointer_prefix_ahead_from(0) {
            Some(self.parse_member_pointer_class_prefix()?)
        } else if self.peek() == &TokenKind::Amp {
            self.advance();
            reference = Some(false);
            None
        } else if self.peek() == &TokenKind::AndAnd {
            self.advance();
            reference = Some(true);
            None
        } else {
            self.expect(TokenKind::Star)?;
            None
        };
        let name = self.parse_declarator_ident(name_error)?;
        // `getpmf()` inside `(S::*getpmf())` is the declared function's own
        // parameter list; the suffix after the closing parenthesis belongs to
        // the pointed-to type.
        let mut entity_params: Option<(Vec<crate::ast::Param>, bool)> = None;
        if self.peek() == &TokenKind::LParen {
            self.advance();
            entity_params = Some(self.parse_function_params_with_variadic()?);
        }
        self.expect(TokenKind::RParen)?;
        // A parenthesized declarator may denote a pointer to function, a
        // pointer to array, or just a grouped pointer. The trailing `)`, `[`,
        // or `(` decides which derivation applies.
        let inner = if self.peek() == &TokenKind::LParen {
            let (fn_params, is_variadic) = self.parse_abstract_fn_params()?;
            let (mut qualifiers, _, _) = self.parse_function_qualifiers()?;
            qualifiers.is_variadic = is_variadic;
            Type::Function {
                return_type: Box::new(base_type),
                param_types: fn_params,
                qualifiers,
            }
        } else if self.peek() == &TokenKind::LBracket {
            self.parse_array_suffix(base_type)?
        } else {
            base_type
        };
        let final_type = match class_name {
            Some(cls) => Type::MemberPointer {
                class_name: cls,
                member_type: Box::new(inner),
            },
            None if reference == Some(false) => Type::Reference(Box::new(inner)),
            None if reference == Some(true) => Type::RvalueReference(Box::new(inner)),
            None => Type::Pointer(Box::new(inner)),
        };
        let entity_type = match entity_params {
            Some((params, is_variadic)) => Type::Function {
                return_type: Box::new(final_type),
                param_types: params.iter().map(|p| p.ty.clone()).collect(),
                qualifiers: FunctionQualifiers {
                    is_variadic,
                    ..FunctionQualifiers::default()
                },
            },
            None => final_type,
        };
        Ok((entity_type, name))
    }
}
