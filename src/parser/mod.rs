//! Recursive-descent parser for the supported C++ subset.
//!
//! See the mdBook guide at `docs/book/internals/parser-and-ast.md`.

use crate::ast::types::Type;
use crate::ast::*;
use crate::diagnostics::{CompileError, ErrorKind};
use crate::lexer::{Token, TokenKind};
use crate::name::QualifiedName;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

mod atom;
mod base_classes;
mod decl;
mod decl_constexpr;
mod decl_func;
mod depth_guards;
mod enums_operators;
mod expr;
mod expr_fold;
mod expr_lambda;
mod prefix;
mod static_assert;
mod stmt;
mod stmt_selection;
mod stmt_try;
mod struct_align;
mod struct_constexpr;
mod structs;
mod structs_nested;
mod template;
#[derive(Clone, Copy, Default)]
pub(super) struct MemberMods {
    pub(super) is_virtual: bool,
    pub(super) is_static: bool,
    pub(super) is_explicit: bool,
    pub(super) is_constexpr: bool,
}

mod template_helpers;
mod template_param;
mod template_params;
mod template_variable;
mod types;
pub(crate) mod types_array;
mod types_named;
mod unsupported;

/// Decrements the parser's nesting counter when a recursive parse completes,
/// including on an early error return.
use crate::depth::{DepthCounters, DepthGuard};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    known_types: HashSet<String>,
    known_enums: HashSet<String>,
    pub known_templates: HashSet<String>,
    /// Member function template names. These are templates only in call
    /// position; treating them as type names makes `C::f(x)` parse as a
    /// variable declaration with a parenthesized declarator.
    pub known_call_templates: HashSet<String>,
    /// Whether the last segment parsed by `parse_qualified_tail` was
    /// introduced by the `template` disambiguator.
    pub last_qualified_template_kw: bool,
    pub active_type_params: Vec<HashSet<String>>,
    pub type_aliases: HashMap<String, Type>,
    pub namespace_type_aliases: HashMap<String, (usize, usize)>,
    pub member_types: HashMap<String, Type>,
    /// Parsed `<...>` arguments of struct names, keyed by the canonical name.
    pub struct_template_args: HashMap<String, Vec<Type>>,
    /// Member alias names declared by each class definition, keyed by the
    /// definition's name, including partial-specialization arguments.
    pub struct_member_aliases: HashMap<String, Vec<String>>,
    pub deleted_functions: Vec<String>,
    pub scoped_aliases: Vec<HashMap<String, Type>>,
    pub current_namespace: Vec<String>,
    pub open_namespaces: Vec<String>,
    pub namespace_aliases: HashMap<String, String>,
    pub known_namespaces: HashSet<String>,
    /// Plain names of types declared in `std::...` and at global scope. A
    /// simple `std::X` is kept qualified when both exist so a real global `X`
    /// stays distinct.
    pub std_plain_type_names: HashSet<String>,
    pub global_plain_type_names: HashSet<String>,
    pub active_struct_scopes: Vec<String>,
    pub allow_unknown_types: bool,
    pub preserve_std_unknown_types: bool,
    pub in_template_arg: bool,
    pub template_arg_paren_depth: usize,
    pub(super) shr_splits: Vec<usize>,
    nesting: DepthCounters,
    nesting_exceeded: Cell<bool>,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        let mut known_types = HashSet::new();
        for ty in [
            "void", "bool", "char", "int", "long", "short", "float", "double", "unsigned",
            "signed", "auto", "size_t",
        ] {
            known_types.insert(ty.to_string());
        }
        let known_enums = HashSet::new();
        let known_templates = HashSet::new();
        let active_type_params = Vec::new();
        let mut type_aliases = HashMap::new();
        let member_types = HashMap::new();
        let scoped_aliases = Vec::new();
        type_aliases.insert("nullptr_t".to_string(), Type::Nullptr);
        type_aliases.insert("std::nullptr_t".to_string(), Type::Nullptr);
        type_aliases.insert("ptrdiff_t".to_string(), Type::Int);
        type_aliases.insert("std::ptrdiff_t".to_string(), Type::Int);
        type_aliases.insert("size_t".to_string(), Type::UnsignedInt);
        type_aliases.insert("std::size_t".to_string(), Type::UnsignedInt);

        known_types.insert("nullptr_t".to_string());
        known_types.insert("std::nullptr_t".to_string());
        known_types.insert("ptrdiff_t".to_string());
        known_types.insert("std::ptrdiff_t".to_string());
        known_types.insert("string".to_string());
        known_types.insert("std::string".to_string());
        known_types.insert("ostream".to_string());
        known_types.insert("std::ostream".to_string());
        known_types.insert("istream".to_string());
        known_types.insert("std::istream".to_string());
        known_types.insert("ios_base".to_string());
        known_types.insert("std::ios_base".to_string());

        Self {
            tokens,
            pos: 0,
            known_types,
            known_enums,
            known_templates,
            known_call_templates: HashSet::new(),
            last_qualified_template_kw: false,
            active_type_params,
            type_aliases,
            namespace_type_aliases: HashMap::new(),
            member_types,
            struct_template_args: HashMap::new(),
            struct_member_aliases: HashMap::new(),
            deleted_functions: Vec::new(),
            scoped_aliases,
            current_namespace: Vec::new(),
            open_namespaces: Vec::new(),
            namespace_aliases: HashMap::new(),
            known_namespaces: HashSet::new(),
            std_plain_type_names: HashSet::new(),
            global_plain_type_names: HashSet::new(),
            active_struct_scopes: Vec::new(),
            allow_unknown_types: false,
            preserve_std_unknown_types: false,
            in_template_arg: false,
            template_arg_paren_depth: 0,
            shr_splits: Vec::new(),
            nesting: DepthCounters::new(),
            nesting_exceeded: Cell::new(false),
        }
    }

    pub(super) fn rollback_pos(&mut self, saved_pos: usize, saved_splits: usize) {
        while self.shr_splits.len() > saved_splits {
            if let Some(pos) = self.shr_splits.pop()
                && pos < self.tokens.len()
            {
                self.tokens[pos].kind = TokenKind::Shr;
            }
        }
        self.pos = saved_pos;
    }

    pub(super) fn current(&self) -> &Token {
        static EOF: Token = Token {
            kind: TokenKind::Eof,
            line: 0,
            col: 0,
            span: crate::source::Span::point(crate::source::FileId(0), 0, 0),
        };
        self.tokens.get(self.pos).unwrap_or(&EOF)
    }

    pub(super) fn peek(&self) -> &TokenKind {
        &self.current().kind
    }

    /// The position of the token the parser is looking at.
    pub(super) fn current_pos(&self) -> ExprPos {
        let token = self.current();
        ExprPos::new(token.line, token.col)
    }

    pub(super) fn peek_ahead(&self, n: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + n)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    pub(super) fn advance(&mut self) -> &Token {
        let idx = self.pos;
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        &self.tokens[idx]
    }

    pub(super) fn expect(&mut self, kind: TokenKind) -> Result<(), CompileError> {
        if self.peek() == &kind {
            self.advance();
            Ok(())
        } else {
            Err(CompileError::new(
                format!(
                    "Expected {}, found {}",
                    kind.diagnostic_name(),
                    self.peek().diagnostic_name()
                ),
                self.current().line,
                self.current().col,
            ))
        }
    }

    /// Parses a comma-separated expression list followed by `)`, the argument list of a call, a `new` expression, a parenthesized initializer or a constructor initializer.
    fn try_parse_nested_call_chain(&mut self) -> Result<Option<Expr>, CompileError> {
        let saved_pos = self.pos;
        let saved_splits = self.shr_splits.len();
        // Match chain: Ident ( Ident ( ... ( expr ) ... ) )
        let mut callees: Vec<(String, ExprPos)> = Vec::new();
        let mut guards = Vec::new();
        loop {
            let (name, pos) = match self.peek() {
                TokenKind::Ident(id) => (id.clone(), self.current_pos()),
                _ => break,
            };
            // Look ahead: ident followed by '('
            if self.pos + 1 < self.tokens.len()
                && self.tokens[self.pos + 1].kind == TokenKind::LParen
            {
                match self.enter_call() {
                    Ok(g) => guards.push(g),
                    Err(e) => {
                        self.rollback_pos(saved_pos, saved_splits);
                        return Err(e);
                    }
                }
                callees.push((name, pos));
                self.advance(); // ident
                self.advance(); // (
                if matches!(self.peek(), TokenKind::RParen | TokenKind::Comma) {
                    self.rollback_pos(saved_pos, saved_splits);
                    return Ok(None);
                }
                continue;
            }
            break;
        }
        if callees.len() < 2 {
            self.rollback_pos(saved_pos, saved_splits);
            return Ok(None);
        }
        // Parse innermost arg (not a nested simple ident call we already consumed)
        let mut inner = if self.peek() == &TokenKind::LBrace {
            self.parse_initializer()?
        } else {
            // parse a base expression that may not start another ident( chain
            self.parse_expr_prec(2)?
        };
        // Close the call parens from inside out
        for (name, pos) in callees.into_iter().rev() {
            if self.peek() == &TokenKind::Comma {
                // Not a single-arg chain we can safely handle; bail out.
                self.rollback_pos(saved_pos, saved_splits);
                return Ok(None);
            }
            if self.peek() != &TokenKind::RParen {
                // Might have more args or something else; bail out.
                self.rollback_pos(saved_pos, saved_splits);
                return Ok(None);
            }
            self.advance(); // )
            inner = Expr::Call {
                callee: Box::new(Expr::Identifier(name)),
                args: vec![inner],
                pos,
                dependent: false,
            };
            // The result may have postfix ops? In our chain, no. But be safe.
        }
        Ok(Some(inner))
    }

    pub(super) fn parse_paren_expr_list(&mut self) -> Result<Vec<Expr>, CompileError> {
        let mut args = Vec::new();
        while self.peek() != &TokenKind::RParen && self.peek() != &TokenKind::Eof {
            let mut arg = if self.peek() == &TokenKind::LBrace {
                self.parse_initializer()?
            } else if let Some(expr) = self.try_parse_nested_call_chain()? {
                expr
            } else {
                self.parse_expr_prec(2)?
            };
            if self.peek() == &TokenKind::Ellipsis {
                let pos = self.current_pos();
                self.advance();
                arg = Expr::PackExpansion {
                    pattern: Box::new(arg),
                    pos,
                };
            }
            args.push(arg);
            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        Ok(args)
    }

    /// Parses a braced expression list `{ ... }` and returns the elements and position.
    pub(super) fn parse_brace_expr_list(&mut self) -> Result<(Vec<Expr>, ExprPos), CompileError> {
        let pos = self.current_pos();
        self.expect(TokenKind::LBrace)?;
        let mut list = Vec::new();
        while self.peek() != &TokenKind::RBrace && self.peek() != &TokenKind::Eof {
            let mut elem = self.parse_initializer()?;
            if self.peek() == &TokenKind::Ellipsis {
                let elem_pos = self.current_pos();
                self.advance();
                elem = Expr::PackExpansion {
                    pattern: Box::new(elem),
                    pos: elem_pos,
                };
            }
            list.push(elem);
            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RBrace)?;
        Ok((list, pos))
    }

    /// Resolves namespace aliases in `name` to the canonical target.
    pub fn resolve_namespace_alias(&self, name: &str) -> String {
        let mut current = name.to_string();
        for _ in 0..16 {
            let mut matched = false;
            let parts: Vec<&str> = current.split("::").collect();
            for i in (1..parts.len()).rev() {
                let prefix = parts[..i].join("::");
                if let Some(target) = self.lookup_parser_namespace_alias(&prefix) {
                    let suffix = parts[i..].join("::");
                    current = format!("{}::{}", target, suffix);
                    matched = true;
                    break;
                }
            }
            if !matched && let Some(target) = self.lookup_parser_namespace_alias(&current) {
                current = target.clone();
                matched = true;
            }
            if !matched {
                break;
            }
        }
        current
    }

    fn lookup_parser_namespace_alias(&self, name: &str) -> Option<&String> {
        if let Some(target) = self.namespace_aliases.get(name) {
            return Some(target);
        }
        if !self.current_namespace.is_empty() {
            let qualified = format!("{}::{}", self.current_namespace.join("::"), name);
            if let Some(target) = self.namespace_aliases.get(&qualified) {
                return Some(target);
            }
        }
        None
    }

    /// Prefixes `name` with the enclosing struct or namespace when it is not already qualified.
    pub(super) fn qualify_name(&self, name: String) -> String {
        if name.contains("::") {
            return name;
        }
        if let Some(enclosing) = self.active_struct_scopes.last() {
            return format!("{}::{}", enclosing, name);
        }
        if self.current_namespace.is_empty() {
            name
        } else {
            format!("{}::{}", self.current_namespace.join("::"), name)
        }
    }

    /// Records a type alias under `name` and marks the name as known.
    pub(super) fn register_type_alias(&mut self, name: String, ty: Type, pos: (usize, usize)) {
        self.namespace_type_aliases.insert(name.clone(), pos);
        self.type_aliases.insert(name.clone(), ty);
        self.known_types.insert(name);
    }

    /// Records a type alias declared inside a class under the qualified `Class::alias` spelling.
    pub(super) fn register_member_alias(&mut self, owner: &str, alias: String, mut ty: Type) {
        let names = self
            .struct_member_aliases
            .entry(owner.to_string())
            .or_default();
        if !names.contains(&alias) {
            names.push(alias.clone());
        }
        let qualified = format!("{}::{}", owner, alias);
        ty.set_decltype_alias(qualified.clone());
        self.type_aliases.insert(qualified.clone(), ty);
        self.known_types.insert(qualified);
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
            let args = self.parse_template_args()?;
            let args_str = args
                .iter()
                .map(|a| a.to_c_type())
                .collect::<Vec<_>>()
                .join(", ");
            id = format!("{}<{}>", id, args_str);
        }
        while self.peek() == &TokenKind::ColonColon {
            self.advance();
            if self.peek() == &TokenKind::KwTemplate {
                self.advance();
                self.last_qualified_template_kw = true;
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
                    let args = self.parse_template_args()?;
                    let rendered = args
                        .iter()
                        .map(Type::to_c_type)
                        .collect::<Vec<_>>()
                        .join(", ");
                    op = format!("{op}<{rendered}>");
                }
                id = format!("{}::{}", id, op);
            } else {
                match self.advance().kind.clone() {
                    TokenKind::Ident(sub) => {
                        id = format!("{}::{}", id, sub);
                        if self.is_template_qualifier_ahead() {
                            let args = self.parse_template_args()?;
                            let args_str = args
                                .iter()
                                .map(|a| a.to_c_type())
                                .collect::<Vec<_>>()
                                .join(", ");
                            id = format!("{}<{}>", id, args_str);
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

    pub fn is_active_type_param(&self, name: &str) -> bool {
        self.active_type_params.iter().any(|s| s.contains(name))
    }

    pub fn is_known_template(&self, name: &str) -> bool {
        if self.known_templates.contains(name)
            || self
                .known_templates
                .contains(QualifiedName::new(name).plain())
        {
            return true;
        }
        if name.contains('<') {
            let stripped = template_helpers::strip_template_args(name);
            if self.known_templates.contains(&stripped)
                || self
                    .known_templates
                    .contains(QualifiedName::new(&stripped).plain())
            {
                return true;
            }
        }
        if let Some(short) = name.rsplit("::").next()
            && short != name
            && self.known_templates.contains(short)
        {
            return true;
        }
        false
    }
}

impl Parser {
    pub fn parse_program(&mut self) -> Result<Program, CompileError> {
        let mut declarations = Vec::new();
        while self.peek() != &TokenKind::Eof {
            self.parse_declaration(&mut declarations)?;
        }
        Ok(Program {
            declarations,
            deleted_functions: std::mem::take(&mut self.deleted_functions),
            type_aliases: self.type_aliases.clone(),
            namespace_type_aliases: self.namespace_type_aliases.clone(),
        })
    }
}

#[cfg(test)]
mod fold_tests;
#[cfg(test)]
mod member_ptr_tests;
#[cfg(test)]
mod tests;
