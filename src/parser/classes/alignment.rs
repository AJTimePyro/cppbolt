use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::lexer::TokenKind;
use crate::parser::*;

pub(in crate::parser) enum AlignasSpec {
    Dependent(String),
    Type(Type),
    Concrete(usize),
}

impl AlignasSpec {
    pub fn to_type(&self) -> Type {
        match self {
            AlignasSpec::Dependent(pack) => {
                Type::DependentAlignas(Box::new(Type::Void), pack.clone())
            }
            AlignasSpec::Type(ty) => {
                Type::AlignedToType(Box::new(Type::Void), Box::new(ty.clone()))
            }
            AlignasSpec::Concrete(align) => Type::Aligned(Box::new(Type::Void), *align),
        }
    }

    pub fn wrap_type(self, ty: Type) -> Type {
        match self {
            AlignasSpec::Dependent(pack) => Type::DependentAlignas(Box::new(ty), pack),
            AlignasSpec::Type(align_ty) => Type::AlignedToType(Box::new(ty), Box::new(align_ty)),
            AlignasSpec::Concrete(align) => Type::Aligned(Box::new(ty), align),
        }
    }
}

impl Parser {
    pub(in crate::parser) fn is_struct_after_alignas(&self) -> bool {
        if self.peek() != &TokenKind::KwAlignas {
            return false;
        }
        let mut depth = 0;
        let mut idx = 1;
        while let Some(tok) = self.tokens.get(self.pos + idx) {
            match tok.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        idx += 1;
                        if let Some(next) = self.tokens.get(self.pos + idx) {
                            return matches!(next.kind, TokenKind::KwStruct | TokenKind::KwClass);
                        }
                        return false;
                    }
                }
                _ => {}
            }
            idx += 1;
        }
        false
    }

    pub(in crate::parser) fn parse_alignas_spec(&mut self) -> Result<AlignasSpec, CompileError> {
        self.expect(TokenKind::KwAlignas)?;
        self.expect(TokenKind::LParen)?;

        if self.peek() == &TokenKind::KwAlignof && self.peek_ahead(1) == &TokenKind::LParen {
            self.advance();
            self.advance();
            let ty = self.parse_type()?;
            self.expect(TokenKind::RParen)?;
            if self.peek() == &TokenKind::Ellipsis {
                self.advance();
                self.expect(TokenKind::RParen)?;
                if let Type::Pointer(_) = ty {
                    let align = ty.align_of(&HashMap::default());
                    return Ok(AlignasSpec::Concrete(align));
                }
                if let Some(pack) = extract_pack_from_type(&ty) {
                    return Ok(AlignasSpec::Dependent(pack));
                }
                return Err(CompileError::new(
                    "pack expansion does not contain any unexpanded parameter packs",
                    self.current().line,
                    self.current().col,
                ));
            }
            self.expect(TokenKind::RParen)?;
            return Ok(alignas_spec_for_type(ty));
        }

        if let TokenKind::Ident(id) = self.peek() {
            let is_ellipsis = self.peek_ahead(1) == &TokenKind::Ellipsis;
            if is_ellipsis || self.is_active_type_param(id) {
                let pack = id.clone();
                self.advance();
                if self.peek() == &TokenKind::Ellipsis {
                    self.advance();
                }
                self.expect(TokenKind::RParen)?;
                return Ok(AlignasSpec::Dependent(pack));
            }
        }

        if self.is_type_start() {
            let ty = self.parse_type()?;
            self.expect(TokenKind::RParen)?;
            return Ok(alignas_spec_for_type(ty));
        }

        let expr = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        let align = match crate::sema::constexpr::eval::eval_integral_constexpr(&expr, None) {
            Ok(v) if v > 0 => v as usize,
            _ => 1,
        };
        Ok(AlignasSpec::Concrete(align))
    }
}

fn alignas_spec_for_type(ty: Type) -> AlignasSpec {
    match ty.fixed_align() {
        Some(align) => AlignasSpec::Concrete(align),
        None => AlignasSpec::Type(ty),
    }
}

fn extract_pack_from_type(ty: &Type) -> Option<String> {
    match ty {
        Type::TypeParam(name) => Some(name.clone()),
        Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Const(inner) => extract_pack_from_type(inner),
        Type::TemplateInstance { args, .. } => args.iter().find_map(extract_pack_from_type),
        _ => None,
    }
}
