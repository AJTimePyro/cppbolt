//! Member declarators and field declarations of a class.

use super::body::StructBody;
use crate::parser::*;

impl Parser {
    /// Parses the declarator of a class member: a function-pointer
    /// declarator, an operator name, or an ordinary name.
    pub(in crate::parser) fn parse_member_declarator(
        &mut self,
        specifiers: &Type,
    ) -> Result<(Type, String, bool), CompileError> {
        if self.is_function_pointer_declarator_ahead() {
            let (ty, name) = self.parse_function_pointer_declarator(
                specifiers.clone(),
                Some("Expected member identifier"),
            )?;
            return Ok((ty, name, true));
        }
        let ty = self.parse_declarator_prefix(specifiers)?;
        let fname = if self.peek() == &TokenKind::KwOperator {
            self.advance();
            self.parse_operator_name()?
        } else {
            match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected member identifier",
                        self.current().line,
                        self.current().col,
                    ));
                }
            }
        };
        Ok((ty, fname, false))
    }

    /// Parses a field declaration of a class, including comma-separated
    /// declarators and static fields with initializers.
    ///
    /// `specifiers` is the declaration's specifier type. Each declarator
    /// applies its own pointer, reference and array suffixes to it, so
    /// `int *p, q;` declares `p` as `int *` and `q` as `int`.
    pub(in crate::parser) fn parse_struct_field(
        &mut self,
        body: &mut StructBody,
        fname: String,
        ty: &Type,
        specifiers: &Type,
        mods: MemberMods,
    ) -> Result<(), CompileError> {
        let mut final_ty = self.parse_array_suffix(ty.clone())?;
        if mods.is_constexpr {
            final_ty = Type::Const(Box::new(final_ty));
        }
        if body.is_private {
            body.private_members.push(fname.clone());
        }
        if mods.is_mutable
            && (mods.is_static || final_ty.is_reference() || final_ty.strip_reference().is_const())
        {
            return Err(CompileError::new(
                "mutable is only allowed on a non-static, non-const, non-reference data member",
                self.current().line,
                self.current().col,
            ));
        }
        if mods.is_mutable {
            body.mutable_members.push(fname.clone());
        }
        if mods.is_static {
            let init = match self.peek() {
                TokenKind::Assign => {
                    self.advance();
                    Some(self.parse_initializer()?)
                }
                _ => None,
            };
            self.expect(TokenKind::Semi)?;
            body.static_fields.push((fname, final_ty, init));
        } else {
            let init =
                super::member_initializers::parse_optional_member_init(self, body, &final_ty)?;
            body.fields.push((fname, final_ty, init));
            while self.peek() == &TokenKind::Comma {
                self.advance();
                let (next_ty, next_fname) =
                    self.parse_declarator(specifiers, "Expected member identifier after comma")?;
                if body.is_private {
                    body.private_members.push(next_fname.clone());
                }
                if mods.is_mutable {
                    body.mutable_members.push(next_fname.clone());
                }
                let next_init =
                    super::member_initializers::parse_optional_member_init(self, body, &next_ty)?;
                body.fields.push((next_fname, next_ty, next_init));
            }
            self.expect(TokenKind::Semi)?;
        }
        Ok(())
    }
}

/// Applies a parsed `alignas` specifier (a `Void` wrapped in `Aligned` or
/// `DependentAlignas`) to `ty`.
pub(in crate::parser) fn wrap_align(align: Type, ty: Type) -> Type {
    match align {
        Type::Aligned(_, a) => Type::Aligned(Box::new(ty), a),
        Type::DependentAlignas(_, pack) => Type::DependentAlignas(Box::new(ty), pack),
        other => other,
    }
}
