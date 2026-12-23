//! Base-clause parsing for structs and classes.

use crate::parser::*;

impl Parser {
    fn parse_base_access(&mut self, is_class: bool) -> Result<BaseAccess, CompileError> {
        let mut access = if is_class {
            BaseAccess::Private
        } else {
            BaseAccess::Public
        };
        while matches!(
            self.peek(),
            TokenKind::KwPublic
                | TokenKind::KwPrivate
                | TokenKind::KwProtected
                | TokenKind::KwVirtual
        ) {
            if self.peek() == &TokenKind::KwVirtual {
                return Err(CompileError::new(
                    "virtual inheritance is not supported",
                    self.current().line,
                    self.current().col,
                ));
            }
            access = match self.peek() {
                TokenKind::KwPublic => BaseAccess::Public,
                TokenKind::KwProtected => BaseAccess::Protected,
                _ => BaseAccess::Private,
            };
            self.advance();
        }
        Ok(access)
    }

    fn parse_single_base_name(&mut self) -> Result<String, CompileError> {
        match self.advance().kind.clone() {
            TokenKind::Ident(base) => {
                let mut base = self.parse_qualified_tail(base, None)?;
                if self.peek() == &TokenKind::Lt {
                    self.append_template_args(&mut base)?;
                }
                if self.peek() == &TokenKind::Ellipsis {
                    self.advance();
                    base.push_str("...");
                }
                Ok(base)
            }
            _ => Err(CompileError::new(
                "Expected base class name",
                self.current().line,
                self.current().col,
            )),
        }
    }

    pub(in crate::parser) fn parse_base_classes(
        &mut self,
        is_class: bool,
    ) -> Result<Vec<(String, BaseAccess)>, CompileError> {
        let mut base_classes = Vec::new();
        if self.peek() == &TokenKind::Colon {
            self.advance();
            loop {
                let access = self.parse_base_access(is_class)?;
                let base_token = self.current().clone();
                let base = self.parse_single_base_name()?;
                if base_classes.iter().any(|(name, _)| name == &base) {
                    return Err(CompileError::new(
                        format!(
                            "base class '{base}' specified more than once as a direct base class"
                        ),
                        base_token.line,
                        base_token.col,
                    ));
                }
                base_classes.push((base, access));
                if self.peek() == &TokenKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        Ok(base_classes)
    }

    /// Makes the names declared inside each base visible under the derived
    /// class: a nested class or alias of a base is also a member of the
    /// derived class ([class.derived]/1, [class.member.lookup]/4). The parser
    /// needs the spelling to disambiguate declarations before sema runs.
    pub(in crate::parser) fn propagate_base_member_names(
        &mut self,
        base_classes: &[(String, BaseAccess)],
        derived: &str,
    ) {
        for (base, _) in base_classes {
            let prefix = format!("{}::", base);
            let inherited: Vec<String> = self
                .known_types
                .iter()
                .filter(|name| name.starts_with(&prefix))
                .cloned()
                .collect();
            for name in inherited {
                let member = &name[prefix.len()..];
                self.known_types.insert(format!("{}::{}", derived, member));
            }
        }
    }
}
