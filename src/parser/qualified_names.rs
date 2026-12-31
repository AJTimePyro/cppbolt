//! Qualified names and `std::` namespace normalization.

use crate::parser::*;

impl Parser {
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
            if self.type_aliases.contains_key(&name) {
                return name;
            }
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

    pub(super) fn append_template_args(
        &mut self,
        name: &mut String,
    ) -> Result<Vec<Type>, CompileError> {
        let args = self.parse_template_args()?;
        name.push('<');
        name.push_str(
            &args
                .iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", "),
        );
        name.push('>');
        Ok(args)
    }

    /// Parses the `::`-separated tail of a qualified name, appending every
    /// segment to `id`.
    ///
    /// `error_pos` is the position reported when a segment is missing;
    /// `None` reports the position the parser stopped at.
    pub(super) fn parse_qualified_tail(
        &mut self,
        mut id: String,
        error_pos: Option<(usize, usize)>,
    ) -> Result<String, CompileError> {
        self.last_qualified_template_kw = false;
        if self.is_template_qualifier_ahead() {
            self.append_template_args(&mut id)?;
        }
        while self.peek() == &TokenKind::ColonColon {
            self.advance();
            self.last_qualified_template_kw = self.peek() == &TokenKind::KwTemplate;
            if self.last_qualified_template_kw {
                self.advance();
            }
            if self.peek() == &TokenKind::Tilde {
                self.advance();
                match self.advance().kind.clone() {
                    TokenKind::Ident(sub) => {
                        id = format!("{}::~{}", id, sub);
                    }
                    _ => {
                        let (line, col) =
                            error_pos.unwrap_or_else(|| (self.current().line, self.current().col));
                        return Err(CompileError::new(
                            "Expected identifier after '~'",
                            line,
                            col,
                        ));
                    }
                }
            } else if self.peek() == &TokenKind::KwOperator {
                self.advance();
                let mut op = self.parse_operator_or_conversion_name()?;
                if self.peek() == &TokenKind::Lt
                    && (self.last_qualified_template_kw || self.is_call_template_args_ahead())
                {
                    self.append_template_args(&mut op)?;
                }
                id = format!("{}::{}", id, op);
            } else {
                match self.advance().kind.clone() {
                    TokenKind::Ident(sub) => {
                        id = format!("{}::{}", id, sub);
                        if self.is_template_qualifier_ahead()
                            || (self.last_qualified_template_kw
                                && self.is_call_template_args_ahead())
                        {
                            self.append_template_args(&mut id)?;
                        }
                    }
                    _ => {
                        let (line, col) =
                            error_pos.unwrap_or_else(|| (self.current().line, self.current().col));
                        return Err(CompileError::new(
                            "Expected identifier after '::'",
                            line,
                            col,
                        ));
                    }
                }
            }
        }
        Ok(id)
    }
}
