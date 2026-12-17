use super::expr::Expr;
use super::types::Type;

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub line: usize,
    pub col: usize,
}

impl Stmt {
    pub fn new(kind: StmtKind, line: usize, col: usize) -> Self {
        Self { kind, line, col }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Compound(Vec<Stmt>),
    UsingNamespace(String),
    UsingDecl(String),
    TypeAlias {
        name: String,
        ty: Type,
    },
    NamespaceAlias {
        alias: String,
        target: String,
    },
    VarDecl {
        name: String,
        ty: Type,
        init: Option<Expr>,
        /// True for `T x(args)` and `T x{args}`, false for `T x = value`.
        is_direct: bool,
        is_static: bool,
    },
    /// Several declarators of one declaration, such as `int a, b = 2;`.
    ///
    /// The declarators share one scope with their surroundings, so this is not
    /// a `Compound`: `int a, b; a = 1;` must still see `a` afterwards.
    VarDeclGroup(Vec<Stmt>),
    StaticAssert {
        condition: Expr,
        message: Option<String>,
    },
    Expr(Expr),
    If {
        /// The `if` arm followed by every `else if` arm, in source order.
        branches: Vec<(Expr, Box<Stmt>)>,
        else_stmt: Option<Box<Stmt>>,
        /// `if constexpr`: the condition must be a constant expression and,
        /// during template instantiation, the discarded substatement is not
        /// instantiated ([stmt.if]/2).
        is_constexpr: bool,
    },
    While {
        cond: Expr,
        body: Box<Stmt>,
    },
    DoWhile {
        body: Box<Stmt>,
        cond: Expr,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Expr>,
        body: Box<Stmt>,
    },
    RangeFor {
        decl: Box<Stmt>,
        range: Expr,
        body: Box<Stmt>,
    },
    StructuredBinding {
        bindings: Vec<String>,
        ty: Type,
        init: Expr,
    },
    Switch {
        expr: Expr,
        body: Box<Stmt>,
    },
    Case(Expr, i64),
    Default,
    Break,
    Continue,
    /// A return expression and the selected constructor for a converting return.
    Return(Option<Expr>, Option<String>),
    Throw(Option<Expr>),
    Try {
        try_body: Box<Stmt>,
        catches: Vec<CatchClause>,
    },
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatchClause {
    pub param: Option<(Type, String)>,
    pub body: Box<Stmt>,
}
