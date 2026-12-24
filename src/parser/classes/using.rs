//! Class-scope using-declarations.

use super::body::StructBody;
use crate::parser::*;

impl Parser {
    /// Handles `using Base::member;`: records the base of an inherited
    /// constructor (`using Base::Base;`) and every other qualified use as a
    /// `UsingMemberDecl` for member lookup ([namespace.udecl]/1).
    pub(in crate::parser) fn parse_using_qualified_name(
        &mut self,
        body: &mut StructBody,
    ) -> Result<(), CompileError> {
        let line = self.current().line;
        let col = self.current().col;
        // `using typename B::T;` parses like `using B::T;`: the typename
        // keyword is consumed but the resolved member carries no extra state.
        if self.peek() == &TokenKind::KwTypename {
            self.advance();
        }
        let mut last_cc = None;
        let mut angle = 0i32;
        let mut i = self.pos;
        while i < self.tokens.len()
            && !matches!(self.tokens[i].kind, TokenKind::Semi | TokenKind::Eof)
        {
            match self.tokens[i].kind {
                TokenKind::Lt => angle += 1,
                TokenKind::Gt => angle -= 1,
                TokenKind::Shr => angle -= 2,
                TokenKind::ColonColon if angle == 0 => last_cc = Some(i),
                _ => {}
            }
            i += 1;
        }
        let Some(cc) = last_cc else {
            return Err(CompileError::new(
                "Expected '::' in using-declaration",
                self.current().line,
                self.current().col,
            ));
        };
        let member = match self.tokens.get(cc + 1).map(|t| t.kind.clone()) {
            Some(TokenKind::Ident(id)) => id,
            _ => String::new(),
        };
        let names_base = !member.is_empty() && self.using_base_last_ident(cc) == member;
        // Parse the target as a type-id, stopping it at the `::` with a
        // temporary terminator so a nested-type parse cannot eat the member
        // name.
        let saved = self.tokens[cc].clone();
        self.tokens[cc].kind = TokenKind::Semi;
        let parsed = self.parse_type_id();
        self.tokens[cc] = saved;
        let target = parsed?;
        if names_base {
            body.inherited_ctor_bases.push(target.to_c_type());
            self.pos = cc + 2;
        } else {
            self.pos = cc + 1;
            let member = if self.peek() == &TokenKind::KwOperator {
                self.advance();
                self.parse_operator_or_conversion_name()?
            } else {
                match self.advance().kind.clone() {
                    TokenKind::Ident(id) => id,
                    _ => {
                        return Err(CompileError::new(
                            "Expected member name in using-declaration",
                            self.current().line,
                            self.current().col,
                        ));
                    }
                }
            };
            body.using_members.push(UsingMemberDecl {
                target,
                member,
                access_private: body.is_private,
                access_protected: body.is_protected,
                line,
                col,
            });
        }
        self.expect(TokenKind::Semi)?;
        Ok(())
    }

    /// The identifier that names the base in `Base<Args>::Base`, scanning
    /// backwards from the `::`.
    fn using_base_last_ident(&self, cc: usize) -> String {
        let mut i = cc;
        let mut depth = 0i32;
        while i > self.pos {
            i -= 1;
            match self.tokens[i].kind {
                TokenKind::Gt => depth += 1,
                TokenKind::Shr => depth += 2,
                TokenKind::Lt => depth -= 1,
                TokenKind::Ident(ref id) if depth == 0 => return id.clone(),
                _ => {}
            }
        }
        String::new()
    }
}
