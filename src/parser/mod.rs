//! Recursive-descent parser for the supported C++ subset.
//!
//! See the mdBook guide at `docs/book/internals/parser-and-ast.md`.

mod classes;
mod declarations;
mod depth_guards;
mod expressions;
mod qualified_names;
mod statements;
mod templates;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_packs;
pub(crate) mod types;

use crate::ast::types::Type;
use crate::ast::*;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::CompileError;
use crate::lexer::{Token, TokenKind};
use crate::name::QualifiedName;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Copy, Default)]
pub(super) struct MemberMods {
    pub(super) is_virtual: bool,
    pub(super) is_static: bool,
    pub(super) is_explicit: bool,
    pub(super) is_constexpr: bool,
    pub(super) is_mutable: bool,
}

/// Decrements the parser's nesting counter when a recursive parse completes,
/// including on an early error return.
use crate::depth::{DepthCounters, DepthGuard};

/// A bare dependent qualified type accepted under leniency, as
/// (spelling, base, line, column).
type BareDependentRecord = Option<(String, String, usize, usize)>;

pub struct Parser {
    tokens: Vec<Token>,
    delimiter_ends: Vec<usize>,
    pos: usize,
    known_types: HashSet<String>,
    /// Underlying type of each enum, keyed by its declaration name.
    enum_underlying: HashMap<String, Type>,
    /// Enums declared opaquely (`enum E : int;`), whose later definition must
    /// keep the declared underlying type.
    opaque_enums: HashSet<String>,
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
    /// Direct base names by class definition name, for resolving inherited
    /// type names in class bodies.
    pub struct_bases: HashMap<String, Vec<String>>,
    pub deleted_functions: Vec<String>,
    pub scoped_aliases: Vec<HashMap<String, Type>>,
    /// Names declared by locals, parameters and handlers in each active scope.
    /// A local shadows a template of the same name during `<` disambiguation.
    pub scoped_locals: Vec<HashSet<String>>,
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
    /// Depth of active class member-specifications. The parser replays
    /// complete-class contexts when it finishes the outermost class.
    defer_class_members: usize,
    /// True while a deferred region is re-parsed, so it is parsed normally.
    deferred_replay: bool,
    /// Token range of a member body just parsed, attached to its member.
    pending_deferred: Option<(usize, Vec<HashSet<String>>)>,
    /// Ranges of a member's default arguments and noexcept-specifier, attached
    /// once the member itself is pushed.
    pending_regions: Vec<classes::deferred::PendingRegion>,
    /// Friend whose deferred regions are being collected, attached once the
    /// friend is pushed.
    pending_friend: Option<usize>,
    current_param_index: usize,
    /// Regions of nested classes, replayed at the end of the outermost class.
    nested_deferred: Vec<(String, Vec<classes::deferred::DeferredRegion>)>,
    nesting: DepthCounters,
    nesting_exceeded: Cell<bool>,
    /// While greater than zero, dependent qualified types are accepted
    /// without the `typename` disambiguator. Enabled only where the
    /// declaration reading is unambiguous or speculative; elsewhere the
    /// hard error is the failure signal template-argument parsing
    /// relies on to fall back to expression arguments.
    typename_leniency: Rc<Cell<usize>>,
    /// First dependent qualified type accepted only because of leniency,
    /// as (id, base, line, col). Statement-like declaration sites check
    /// this after a successful speculative parse and reject there, where
    /// clang++ requires `typename`; class-member sites never check it.
    bare_dependent_leniency: Rc<std::cell::RefCell<BareDependentRecord>>,
    /// Recording is enabled only while parsing a declaration's specifier
    /// and declarator; types in initializers (casts, qualified calls)
    /// must not be attributed to the declaration.
    record_bare_dependent: Rc<Cell<bool>>,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        let mut known_types = HashSet::default();
        for ty in [
            "void", "bool", "char", "int", "long", "short", "float", "double", "unsigned",
            "signed", "auto", "size_t", "wchar_t", "char16_t", "char32_t",
        ] {
            known_types.insert(ty.to_string());
        }
        let enum_underlying = HashMap::default();
        let opaque_enums = HashSet::default();
        let known_templates = HashSet::default();
        let active_type_params = Vec::new();
        let mut type_aliases = HashMap::default();
        let member_types = HashMap::default();
        let scoped_aliases = Vec::new();
        type_aliases.insert("nullptr_t".to_string(), Type::Nullptr);
        type_aliases.insert("std::nullptr_t".to_string(), Type::Nullptr);
        type_aliases.insert("ptrdiff_t".to_string(), Type::Int);
        type_aliases.insert("std::ptrdiff_t".to_string(), Type::Int);
        type_aliases.insert("size_t".to_string(), Type::UnsignedInt);
        type_aliases.insert("std::size_t".to_string(), Type::UnsignedInt);
        type_aliases.insert("wchar_t".to_string(), Type::WideChar);
        type_aliases.insert("std::wchar_t".to_string(), Type::WideChar);
        type_aliases.insert("char16_t".to_string(), Type::Char16);
        type_aliases.insert("std::char16_t".to_string(), Type::Char16);
        type_aliases.insert("char32_t".to_string(), Type::Char32);
        type_aliases.insert("std::char32_t".to_string(), Type::Char32);

        known_types.insert("nullptr_t".to_string());
        known_types.insert("std::nullptr_t".to_string());
        known_types.insert("wchar_t".to_string());
        known_types.insert("std::wchar_t".to_string());
        known_types.insert("char16_t".to_string());
        known_types.insert("std::char16_t".to_string());
        known_types.insert("char32_t".to_string());
        known_types.insert("std::char32_t".to_string());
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
            delimiter_ends: expressions::folds::delimiter_ends(&tokens),
            tokens,
            pos: 0,
            known_types,
            enum_underlying,
            opaque_enums,
            known_templates,
            known_call_templates: HashSet::default(),
            last_qualified_template_kw: false,
            active_type_params,
            type_aliases,
            namespace_type_aliases: HashMap::default(),
            member_types,
            struct_template_args: HashMap::default(),
            struct_member_aliases: HashMap::default(),
            struct_bases: HashMap::default(),
            deleted_functions: Vec::new(),
            scoped_aliases,
            scoped_locals: Vec::new(),
            current_namespace: Vec::new(),
            open_namespaces: Vec::new(),
            namespace_aliases: HashMap::default(),
            known_namespaces: HashSet::default(),
            std_plain_type_names: HashSet::default(),
            global_plain_type_names: HashSet::default(),
            active_struct_scopes: Vec::new(),
            allow_unknown_types: false,
            preserve_std_unknown_types: false,
            in_template_arg: false,
            template_arg_paren_depth: 0,
            defer_class_members: 0,
            deferred_replay: false,
            pending_deferred: None,
            pending_regions: Vec::new(),
            pending_friend: None,
            current_param_index: 0,
            nested_deferred: Vec::new(),
            shr_splits: Vec::new(),
            nesting: DepthCounters::new(),
            nesting_exceeded: Cell::new(false),
            typename_leniency: Rc::new(Cell::new(0)),
            bare_dependent_leniency: Rc::new(std::cell::RefCell::new(None)),
            record_bare_dependent: Rc::new(Cell::new(false)),
        }
    }

    pub(in crate::parser) fn declare_local(&mut self, name: &str) {
        if let Some(scope) = self.scoped_locals.last_mut() {
            scope.insert(name.to_string());
        }
    }

    pub(in crate::parser) fn is_local_name(&self, name: &str) -> bool {
        !name.contains("::") && self.scoped_locals.iter().any(|scope| scope.contains(name))
    }

    /// Skips C++17 `[[...]]` attribute specifiers. Only a doubled `[` starts an
    /// attribute, so array declarators, `operator[]` and lambda captures keep
    /// their single-bracket meaning.
    pub(in crate::parser) fn skip_cxx_attributes(&mut self) -> Result<(), CompileError> {
        while self.peek() == &TokenKind::LBracket && self.peek_ahead(1) == &TokenKind::LBracket {
            self.advance();
            self.advance();
            let mut depth = 2;
            while depth > 0 {
                match self.peek() {
                    TokenKind::LBracket => depth += 1,
                    TokenKind::RBracket => depth -= 1,
                    TokenKind::Eof => {
                        return Err(CompileError::new(
                            "unterminated attribute specifier",
                            self.current().line,
                            self.current().col,
                        ));
                    }
                    _ => {}
                }
                self.advance();
            }
        }
        Ok(())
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
        let plain = QualifiedName::new(&qualified).plain().to_string();
        if plain != qualified {
            self.type_aliases
                .entry(plain.clone())
                .or_insert_with(|| ty.clone());
            self.known_types.insert(plain);
        }
        self.type_aliases.insert(qualified.clone(), ty);
        self.known_types.insert(qualified);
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
            let stripped = templates::dependence::strip_template_args(name);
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
