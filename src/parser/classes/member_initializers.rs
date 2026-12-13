//! constexpr marker for member functions.

use super::parse::StructBody;
use crate::ast::FieldInit;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::lexer::TokenKind;
use crate::parser::Parser;

pub(in crate::parser) fn mark_constexpr_method(
    body: &mut StructBody,
    before: usize,
    is_constexpr: bool,
) {
    if is_constexpr
        && body.methods.len() > before
        && let Some(method) = body.methods.last_mut()
    {
        method.qualifiers.is_constexpr = true;
    }
}

pub(in crate::parser) fn parse_optional_member_init(
    parser: &mut Parser,
    body: &mut StructBody,
    ty: &Type,
) -> Result<FieldInit, CompileError> {
    let is_assign = parser.peek() == &TokenKind::Assign;
    if !is_assign && parser.peek() != &TokenKind::LBrace {
        return Ok(None);
    }
    let tok = if is_assign {
        parser.advance().clone()
    } else {
        parser.current().clone()
    };
    if parser.defer_member_body() {
        // A default member initializer is a complete-class context: keep its
        // token range for the end of the class.
        let start = parser.pos;
        let end = parser.skip_to_member_boundary();
        body.deferred.push(super::deferred::DeferredRegion {
            target: super::deferred::DeferredTarget::FieldInit(body.fields.len(), is_assign),
            start,
            end,
            type_params: parser.active_type_params.clone(),
            struct_scopes: parser.active_struct_scopes.clone(),
        });
        parser.pos = end;
        return Ok(None);
    }
    let mut init = parser.parse_initializer()?;
    if !is_assign && let Expr::InitializerList { elements, pos } = &mut init {
        init = Expr::TypedInitList {
            ty: ty.clone(),
            elements: std::mem::take(elements),
            pos: *pos,
        };
    }
    Ok(Some((init, tok.line, tok.col)))
}
