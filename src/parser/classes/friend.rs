//! Friend declarations in class bodies.

use super::parse::StructBody;
use crate::ast::decl::FriendType;
use crate::parser::*;

impl Parser {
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
        // Friend bodies and default arguments attach to `body.friends`, not to
        // a method, so `pending_friend` routes their deferred regions there.
        // A nested class's friends are emitted before the outer class replays
        // its deferred regions, so only the outermost class defers them.
        let defer_friend = self.defer_member_body() && self.defer_class_members == 1;
        let saved_defer = if defer_friend {
            self.defer_class_members
        } else {
            std::mem::replace(&mut self.defer_class_members, 0)
        };
        let parsed = self.parse_function_tail(name, return_type, start.line, start.col);
        self.defer_class_members = saved_defer;
        let mut func = parsed?;
        if let Some(params) = template_params {
            func.template_params = params.to_vec();
        }
        body.friends.push(func);
        if defer_friend {
            self.pending_friend = Some(body.friends.len() - 1);
        }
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
