//! Abstract syntax tree: types, expressions, statements, declarations.
//!
//! See the mdBook guide at `docs/book/internals/parser-and-ast.md`.

pub(crate) mod decl;
pub(crate) mod expr;
pub(crate) mod stmt;
pub(crate) mod template;
pub(crate) mod types;

pub use decl::{
    BaseAccess, Decl, FieldInit, FriendType, FunctionDecl, Param, Program, RefQualifier,
    StaticAssertDecl, StructFieldDecl, UsingMemberDecl,
};
pub use expr::fold::FoldOp;
pub use expr::{
    BinaryOp, CastKind, DefaultCapture, Expr, ExprPos, LambdaCapture, UnaryOp,
    zero_literal_for_type,
};
pub use stmt::{CatchClause, Stmt, StmtKind};
pub use template::{TemplateClass, TemplateDecl, TemplateKind, TemplateParam};
pub use types::FunctionQualifiers;
