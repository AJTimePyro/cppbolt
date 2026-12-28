//! Template parameter list parsing.

use super::dependence::has_pack_in_expr;
use crate::parser::*;

pub(in crate::parser) fn validate_primary_template_params(
    params: &[TemplateParam],
    kind: &str,
) -> Result<(), CompileError> {
    let mut seen_default = false;
    for (i, p) in params.iter().enumerate() {
        if p.is_pack && i + 1 < params.len() {
            return Err(CompileError::new(
                format!("template parameter pack must be the last template parameter in a {kind}"),
                p.line,
                p.col,
            ));
        }
        if p.default_type.is_some() {
            seen_default = true;
        } else if seen_default && !p.is_pack {
            return Err(CompileError::new(
                "template parameter without default follows parameter with default",
                p.line,
                p.col,
            ));
        }
    }
    Ok(())
}

impl Parser {
    pub(in crate::parser) fn parse_template_params(
        &mut self,
    ) -> Result<Vec<TemplateParam>, CompileError> {
        let mut params = Vec::new();
        self.active_type_params.push(HashSet::default());
        let res = self.parse_template_params_inner(&mut params);
        if res.is_err() {
            self.active_type_params.pop();
        }
        res?;
        Ok(params)
    }

    fn parse_template_params_inner(
        &mut self,
        params: &mut Vec<TemplateParam>,
    ) -> Result<(), CompileError> {
        while self.peek() != &TokenKind::Gt && self.peek() != &TokenKind::Shr {
            params.push(self.parse_single_template_param()?);
            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.consume_template_closing_gt()
    }
    fn parse_template_param_type(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<(Option<Type>, String), CompileError> {
        if self.peek() == &TokenKind::KwTypename || self.peek() == &TokenKind::KwClass {
            self.advance();
            return Ok((None, String::new()));
        }
        if !self.is_type_start() {
            return Err(CompileError::new(
                "expected template parameter declaration",
                line,
                col,
            ));
        }
        let specifiers = self.parse_specifier_type()?;
        if self.is_function_pointer_declarator_ahead() {
            let (ty, name) =
                self.parse_function_pointer_declarator(specifiers, Some("expected identifier"))?;
            Ok((Some(ty), name))
        } else {
            Ok((
                Some(self.parse_declarator_prefix(&specifiers)?),
                String::new(),
            ))
        }
    }

    fn parse_single_template_param(&mut self) -> Result<TemplateParam, CompileError> {
        let p_line = self.current().line;
        let p_col = self.current().col;

        if self.peek() == &TokenKind::KwTemplate {
            return self.parse_template_template_param(p_line, p_col);
        }
        let (param_type, declarator_name) = self.parse_template_param_type(p_line, p_col)?;

        let (name, is_pack) =
            self.parse_template_param_name(declarator_name, true, (p_line, p_col))?;
        // Unnamed parameters still need a binding identity for explicit
        // template arguments; synthesize a unique one.
        let name = if name.is_empty() {
            format!("__unnamed_param_{p_line}_{p_col}")
        } else {
            name
        };
        let default_type = self.parse_template_param_default(param_type.as_ref())?;
        Ok(TemplateParam {
            name,
            default_type,
            template_params: None,
            param_type,
            is_pack,
            line: p_line,
            col: p_col,
        })
    }

    pub(in crate::parser) fn parse_template_param_name(
        &mut self,
        declarator_name: String,
        allow_unnamed_default: bool,
        (p_line, p_col): (usize, usize),
    ) -> Result<(String, bool), CompileError> {
        let is_pack = if self.peek() == &TokenKind::Ellipsis {
            self.advance();
            true
        } else {
            false
        };

        let name = if !declarator_name.is_empty() {
            declarator_name
        } else if let TokenKind::Ident(id) = self.peek().clone() {
            self.advance();
            id
        } else if is_pack
            || self.peek() == &TokenKind::Comma
            || self.peek() == &TokenKind::Gt
            || self.peek() == &TokenKind::Shr
            || (allow_unnamed_default && self.peek() == &TokenKind::Assign)
        {
            // An unnamed template parameter such as `typename = void` is
            // valid; the name is not referenced.
            String::new()
        } else {
            return Err(CompileError::new("expected identifier", p_line, p_col));
        };
        if !name.is_empty()
            && let Some(set) = self.active_type_params.last_mut()
        {
            set.insert(name.clone());
        }
        if is_pack && self.peek() == &TokenKind::Assign {
            return Err(CompileError::new(
                "template parameter pack cannot have a default argument",
                self.current().line,
                self.current().col,
            ));
        }
        Ok((name, is_pack))
    }

    fn parse_template_param_default(
        &mut self,
        param_type: Option<&Type>,
    ) -> Result<Option<Type>, CompileError> {
        if self.peek() != &TokenKind::Assign {
            return Ok(None);
        }
        self.advance();
        if param_type.is_some() {
            Ok(Some(self.parse_nttp_const_arg(true)?))
        } else {
            let mut ty = self.parse_type()?;
            // A default type template argument may be an array type whose
            // bound depends on an earlier non-type parameter (`char[N]`).
            if self.peek() == &TokenKind::LBracket {
                ty = self.parse_array_suffix(ty)?;
            }
            Ok(Some(ty))
        }
    }

    pub(in crate::parser) fn parse_nttp_const_arg(
        &mut self,
        is_default: bool,
    ) -> Result<Type, CompileError> {
        let saved_in_template = self.in_template_arg;
        let saved_depth = self.template_arg_paren_depth;
        self.in_template_arg = true;
        self.template_arg_paren_depth = 0;
        let expr_res = self.parse_expr_prec(2);
        self.in_template_arg = saved_in_template;
        self.template_arg_paren_depth = saved_depth;
        let expr = expr_res?;
        if matches!(&expr, Expr::IntLiteral(0, Type::Nullptr)) {
            return Ok(Type::DependentNonType(
                crate::sema::templates::packs::expand::NULL_ARG_PREFIX.to_string(),
            ));
        }
        if let Expr::Unary {
            op: UnaryOp::AddrOf,
            expr: inner,
            ..
        } = &expr
            && let Expr::Identifier(name) = &**inner
        {
            return Ok(Type::DependentNonType(format!(
                "{}{}",
                crate::sema::templates::packs::expand::ADDRESS_ARG_PREFIX,
                name.trim_start_matches("::")
            )));
        }
        if is_default {
            let source = expr.to_source();
            if !source.contains(crate::ast::expr::UNRENDERABLE_EXPR)
                && (source.contains("sizeof(")
                    || source.contains("alignof(")
                    || source.contains("noexcept(")
                    || super::dependence::text_mentions_active(&source, &self.active_type_params))
            {
                return Ok(Type::DependentNonType(source));
            }
        }
        // An expression naming an active template parameter stays dependent:
        // evaluating it here would use a placeholder size for the parameter
        // (e.g. `sizeof(T) > 1` would always be true).
        if let Some(text) = crate::parser::types::arrays::expr_to_dependent_str(&expr)
            && super::dependence::text_mentions_active(&text, &self.active_type_params)
        {
            return Ok(Type::DependentNonType(text));
        }
        match crate::sema::constexpr::eval::eval_integral_constexpr(&expr, None) {
            Ok(val) => Ok(crate::sema::constexpr::eval::typed_nontype_arg(
                &expr, val, None,
            )),
            Err(err) => {
                let is_dep = !self.active_type_params.is_empty() || has_pack_in_expr(&expr);
                if let Some(dep_str) = crate::parser::types::arrays::expr_to_dependent_str(&expr)
                    && (is_dep
                        || dep_str.contains("::")
                        || dep_str.contains("noexcept(")
                        || dep_str.contains("sizeof(")
                        || super::dependence::has_identifier_in_expr(&expr))
                {
                    // A qualified name here is a static const member of some
                    // class template; its value is only known after sema has
                    // instantiated that class, so defer evaluation.
                    Ok(Type::DependentNonType(dep_str))
                } else {
                    Err(err)
                }
            }
        }
    }

    fn parse_template_template_param(
        &mut self,
        p_line: usize,
        p_col: usize,
    ) -> Result<TemplateParam, CompileError> {
        self.advance();
        self.expect(TokenKind::Lt)?;
        let inner_params = self.parse_template_params()?;
        self.active_type_params.pop();
        if self.peek() == &TokenKind::KwClass || self.peek() == &TokenKind::KwTypename {
            self.advance();
        } else {
            return Err(CompileError::new(
                "expected 'class' or 'typename' in template template parameter",
                p_line,
                p_col,
            ));
        }
        let (name, is_pack) =
            self.parse_template_param_name(String::new(), false, (p_line, p_col))?;
        let default_type = if self.peek() == &TokenKind::Assign {
            self.advance();
            // A template-template default names a template rather than a type.
            // A dependent qualified name such as `Tr::template Box` must not go
            // through type-id parsing, which would demand `typename`.
            let qualified = self.peek() == &TokenKind::ColonColon
                || (matches!(self.peek(), TokenKind::Ident(_))
                    && self.peek_ahead(1) == &TokenKind::ColonColon);
            if qualified {
                Some(Type::DependentNested(self.parse_qualified_name()?))
            } else {
                Some(self.parse_type()?)
            }
        } else {
            None
        };
        Ok(TemplateParam {
            name,
            default_type,
            template_params: Some(inner_params),
            param_type: None,
            is_pack,
            line: p_line,
            col: p_col,
        })
    }
}
