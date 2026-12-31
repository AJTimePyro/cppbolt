mod drop;
pub(crate) mod fold;
pub(crate) mod operators;

use super::decl::Param;
use super::stmt::Stmt;
use super::types::Type;
use fold::FoldOp;

pub use operators::{BinaryOp, CastKind, UnaryOp};

/// The default capture mode of a lambda expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultCapture {
    ByValue,
    ByReference,
}

/// An explicitly captured variable in a lambda introducer.
#[derive(Debug, Clone, PartialEq)]
pub struct LambdaCapture {
    pub name: String,
    pub is_reference: bool,
    pub is_pack: bool,
    /// `[*this]`: the capture is a copy of the object instead of a pointer.
    pub by_copy: bool,
}

/// The source position of an expression node.
///
/// The position is the line and column of the first token of the expression
/// in the preprocessed text.  The preprocessor maps it back to the file and
/// line of the original source, so a diagnostic inside a built-in header
/// names the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExprPos {
    pub line: usize,
    pub col: usize,
}

impl ExprPos {
    pub const fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    IntLiteral(i128, Type),
    FloatLiteral(f64, Type),
    BoolLiteral(bool),
    CharLiteral(char),
    StringLiteral(String),
    FuncName {
        owner: String,
        name: String,
    },
    WideCharLiteral(char),
    U16CharLiteral(char),
    U32CharLiteral(char),
    WideStringLiteral(String),
    U16StringLiteral(String),
    U32StringLiteral(String),
    Identifier(String),
    This,
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        pos: ExprPos,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        pos: ExprPos,
    },
    Assign {
        target: Box<Expr>,
        value: Box<Expr>,
        pos: ExprPos,
    },
    CompoundAssign {
        op: BinaryOp,
        target: Box<Expr>,
        value: Box<Expr>,
        pos: ExprPos,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        pos: ExprPos,
        /// True when substitution changed the callee or an argument, meaning
        /// the call is dependent and ADL must run at instantiation.
        dependent: bool,
    },
    ArraySubscript {
        array: Box<Expr>,
        index: Box<Expr>,
        pos: ExprPos,
    },
    MemberAccess {
        object: Box<Expr>,
        member: String,
        is_arrow: bool,
        pos: ExprPos,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Cast {
        kind: CastKind,
        target_type: Type,
        expr: Box<Expr>,
    },
    SizeofType(Type),
    TypeidType(Type),
    TypeidExpr(Box<Expr>),
    AlignofType(Type),
    IsEmptyType(Type),
    SizeofExpr(Box<Expr>),
    InitializerList {
        elements: Vec<Expr>,
        pos: ExprPos,
    },
    TypedInitList {
        ty: Type,
        elements: Vec<Expr>,
        pos: ExprPos,
    },
    New {
        ty: Type,
        args: Vec<Expr>,
        is_array: bool,
        array_size: Option<Box<Expr>>,
        placement: Vec<Expr>,
        is_global: bool,
        value_init: bool,
    },
    Delete {
        expr: Box<Expr>,
        is_array: bool,
        is_global: bool,
    },
    Lambda {
        default_capture: Option<DefaultCapture>,
        captures: Vec<LambdaCapture>,
        params: Vec<Param>,
        return_type: Option<Type>,
        body: Box<Stmt>,
        is_mutable: bool,
        pos: ExprPos,
    },
    SizeofPack {
        name: String,
        pos: ExprPos,
    },
    PackExpansion {
        pattern: Box<Expr>,
        pos: ExprPos,
    },
    FoldExpr {
        op: FoldOp,
        left: Option<Box<Expr>>,
        right: Option<Box<Expr>>,
        pos: ExprPos,
    },
    Noexcept(Box<Expr>, ExprPos),
    Throw(Option<Box<Expr>>, ExprPos),
}

/// Marker emitted by `Expr::to_source` when an expression form cannot be
/// rendered as re-parsable source. Partial-specialization confirmation turns
/// it into a hard error so an unrenderable operand never silently degrades to
/// selecting the primary template.
pub const UNRENDERABLE_EXPR: &str = "@cppbolt_unrenderable@";

impl Expr {
    pub fn pos(&self) -> ExprPos {
        match self {
            Expr::Binary { pos, .. }
            | Expr::Unary { pos, .. }
            | Expr::Assign { pos, .. }
            | Expr::CompoundAssign { pos, .. }
            | Expr::Call { pos, .. }
            | Expr::ArraySubscript { pos, .. }
            | Expr::MemberAccess { pos, .. }
            | Expr::InitializerList { pos, .. }
            | Expr::TypedInitList { pos, .. }
            | Expr::Lambda { pos, .. }
            | Expr::SizeofPack { pos, .. }
            | Expr::PackExpansion { pos, .. }
            | Expr::FoldExpr { pos, .. }
            | Expr::Noexcept(_, pos)
            | Expr::Throw(_, pos) => *pos,
            Expr::Ternary { cond, .. } => cond.pos(),
            Expr::Cast { expr, .. } | Expr::SizeofExpr(expr) | Expr::TypeidExpr(expr) => expr.pos(),
            _ => ExprPos::default(),
        }
    }

    /// Renders the expression as re-parsable C++ source. Used when an
    /// expression is embedded in a type name (for example `decltype(T())`)
    /// that is re-parsed after template substitution. Expression forms that
    /// cannot be rendered emit `UNRENDERABLE_EXPR`, which confirmation turns
    /// into a hard error rather than silently rejecting the candidate.
    pub fn to_source(&self) -> String {
        match self {
            Expr::Identifier(id) => id.clone(),
            Expr::IntLiteral(value, ty) if *ty != Type::Int && ty.is_integer() => format!(
                "static_cast<{}>({})",
                ty.to_c_type(),
                int_literal_source(*value)
            ),
            Expr::IntLiteral(value, _) => value.to_string(),
            Expr::FloatLiteral(value, _) => format!("{value:?}"),
            Expr::BoolLiteral(value) => value.to_string(),
            Expr::CharLiteral(v) => format!("'{}'", v.escape_default()),
            Expr::StringLiteral(v) => format!("\"{}\"", v.escape_default()),
            Expr::FuncName { .. } => "__func__".to_string(),
            Expr::WideCharLiteral(v) => format!("L'{}'", v.escape_default()),
            Expr::U16CharLiteral(v) => format!("u'{}'", v.escape_default()),
            Expr::U32CharLiteral(v) => format!("U'{}'", v.escape_default()),
            Expr::WideStringLiteral(v) => format!("L\"{}\"", v.escape_default()),
            Expr::U16StringLiteral(v) => format!("u\"{}\"", v.escape_default()),
            Expr::U32StringLiteral(v) => format!("U\"{}\"", v.escape_default()),
            Expr::This => "this".to_string(),
            Expr::Call { callee, args, .. } => {
                let rendered = args
                    .iter()
                    .map(Expr::to_source)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}({})", callee.to_source(), rendered)
            }
            Expr::MemberAccess {
                object,
                member,
                is_arrow,
                ..
            } => format!(
                "{}{}{member}",
                object.to_source(),
                if *is_arrow { "->" } else { "." }
            ),
            Expr::ArraySubscript { array, index, .. } => {
                format!("({})[{}]", array.to_source(), index.to_source())
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => format!(
                "({} ? {} : {})",
                cond.to_source(),
                then_expr.to_source(),
                else_expr.to_source()
            ),
            Expr::Cast {
                kind,
                target_type,
                expr,
            } => Self::render_cast_source(*kind, target_type, expr),
            Expr::SizeofType(ty) => format!("sizeof({})", ty.to_c_type()),
            Expr::TypeidType(ty) => format!("typeid({})", ty.to_c_type()),
            Expr::TypeidExpr(expr) => format!("typeid({})", expr.to_source()),
            Expr::AlignofType(ty) => format!("alignof({})", ty.to_c_type()),
            Expr::IsEmptyType(ty) => format!("__is_empty({})", ty.to_c_type()),
            Expr::SizeofExpr(expr) => format!("sizeof({})", expr.to_source()),
            Expr::Noexcept(expr, _) => format!("noexcept({})", expr.to_source()),
            Expr::Throw(Some(e), _) => format!("throw {}", e.to_source()),
            Expr::Throw(None, _) => "throw".to_string(),
            Expr::Unary { .. } => self.render_unary(),
            Expr::Binary { .. } => self.render_binary(),
            _ => UNRENDERABLE_EXPR.to_string(),
        }
    }

    fn render_cast_source(kind: CastKind, target_type: &Type, expr: &Expr) -> String {
        let target = target_type.to_c_type();
        let inner = expr.to_source();
        match kind {
            CastKind::Static => format!("static_cast<{target}>({inner})"),
            CastKind::Reinterpret => format!("reinterpret_cast<{target}>({inner})"),
            CastKind::Const => format!("const_cast<{target}>({inner})"),
            CastKind::Dynamic => format!("dynamic_cast<{target}>({inner})"),
            CastKind::CStyle => format!("({target}){inner}"),
            CastKind::Functional => format!("{target}({inner})"),
        }
    }

    fn render_unary(&self) -> String {
        let Expr::Unary { op, expr, .. } = self else {
            return UNRENDERABLE_EXPR.to_string();
        };
        match op {
            UnaryOp::PostInc => format!("{}++", expr.to_source()),
            UnaryOp::PostDec => format!("{}--", expr.to_source()),
            UnaryOp::PreInc => format!("++{}", expr.to_source()),
            UnaryOp::PreDec => format!("--{}", expr.to_source()),
            UnaryOp::Neg => format!("-{}", expr.to_source()),
            UnaryOp::Plus => format!("+{}", expr.to_source()),
            UnaryOp::Not => format!("!{}", expr.to_source()),
            UnaryOp::BitNot => format!("~{}", expr.to_source()),
            UnaryOp::Deref => format!("*{}", expr.to_source()),
            UnaryOp::AddrOf => format!("&{}", expr.to_source()),
        }
    }

    fn render_binary(&self) -> String {
        let Expr::Binary {
            op, left, right, ..
        } = self
        else {
            return UNRENDERABLE_EXPR.to_string();
        };
        format!(
            "({} {} {})",
            left.to_source(),
            op.symbol(),
            right.to_source()
        )
    }

    pub fn is_lvalue(&self) -> bool {
        match self {
            // A string literal is an lvalue array ([expr.prim.literal]/1).
            Expr::Identifier(_)
            | Expr::ArraySubscript { .. }
            | Expr::StringLiteral(_)
            | Expr::FuncName { .. }
            | Expr::WideStringLiteral(_)
            | Expr::U16StringLiteral(_)
            | Expr::U32StringLiteral(_) => true,
            Expr::MemberAccess {
                object, is_arrow, ..
            } => *is_arrow || object.is_lvalue(),
            // [expr.comma]/1 and [expr.cond]/5: the result has the value
            // category of the selected operand.
            Expr::Binary {
                op: BinaryOp::Comma,
                right,
                ..
            } => right.is_lvalue(),
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => then_expr.is_lvalue() && else_expr.is_lvalue(),
            Expr::Binary { op, left, .. } => match op {
                BinaryOp::ArrowStar => true,
                BinaryOp::DotStar => left.is_lvalue(),
                _ => false,
            },
            Expr::Unary {
                op: UnaryOp::Deref, ..
            } => true,
            Expr::Assign { .. } | Expr::CompoundAssign { .. } => true,
            Expr::Cast { target_type, .. } => target_type.is_lvalue_reference(),
            _ => false,
        }
    }

    pub fn is_string_literal(&self) -> bool {
        matches!(
            self,
            Expr::StringLiteral { .. }
                | Expr::FuncName { .. }
                | Expr::WideStringLiteral { .. }
                | Expr::U16StringLiteral { .. }
                | Expr::U32StringLiteral { .. }
        )
    }
}

/// Preserves the value when the rendered literal is parsed again. The
/// magnitude of `LLONG_MIN` and values above `LLONG_MAX` need special spelling.
fn int_literal_source(value: i128) -> String {
    if value == i64::MIN as i128 {
        "(-9223372036854775807LL - 1LL)".to_string()
    } else if i64::try_from(value).is_ok() {
        value.to_string()
    } else {
        format!("{value}ULL")
    }
}

/// The UTF-16 code units of a decoded literal text.
///
/// Literal text is stored as code points; astral code points split into a
/// surrogate pair here, at the points that need char16_t code units.
pub fn utf16_code_units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The number of char16_t elements in a decoded u16 literal, excluding the
/// terminating null.
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

pub fn zero_literal_for_type(ty: &Type) -> Expr {
    match ty.strip_const() {
        Type::Bool => Expr::BoolLiteral(false),
        Type::Float | Type::Double | Type::LongDouble => Expr::FloatLiteral(0.0, ty.clone()),
        Type::Char | Type::SignedChar | Type::UnsignedChar => Expr::CharLiteral('\0'),
        _ => Expr::IntLiteral(0, ty.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_typed_init_list_drops_without_overflow() {
        let mut cur = Expr::IntLiteral(1, Type::Int);
        for _ in 0..10_000 {
            cur = Expr::TypedInitList {
                ty: Type::Int,
                elements: vec![cur],
                pos: ExprPos::new(1, 1),
            };
        }
        drop(cur);
    }

    #[test]
    fn deep_initializer_list_drops_without_overflow() {
        let mut cur = Expr::IntLiteral(1, Type::Int);
        for _ in 0..10_000 {
            cur = Expr::InitializerList {
                elements: vec![cur],
                pos: ExprPos::new(1, 1),
            };
        }
        drop(cur);
    }

    #[test]
    fn deep_pack_expansion_drops_without_overflow() {
        let mut cur = Expr::IntLiteral(1, Type::Int);
        for _ in 0..10_000 {
            cur = Expr::PackExpansion {
                pattern: Box::new(cur),
                pos: ExprPos::new(1, 1),
            };
        }
        drop(cur);
    }

    #[test]
    fn deep_fold_expr_drops_without_overflow() {
        let mut cur = Expr::IntLiteral(1, Type::Int);
        for _ in 0..10_000 {
            cur = Expr::FoldExpr {
                op: FoldOp::Binary(BinaryOp::Add),
                left: Some(Box::new(cur)),
                right: None,
                pos: ExprPos::new(1, 1),
            };
        }
        drop(cur);
    }

    #[test]
    fn deep_binary_expr_drops_without_overflow() {
        let mut cur = Expr::IntLiteral(1, Type::Int);
        for _ in 0..10_000 {
            cur = Expr::Binary {
                op: BinaryOp::Add,
                left: Box::new(cur),
                right: Box::new(Expr::IntLiteral(1, Type::Int)),
                pos: ExprPos::new(1, 1),
            };
        }
        drop(cur);
    }

    #[test]
    fn test_sizeof_pack_expr() {
        let expr = Expr::SizeofPack {
            name: "Args".to_string(),
            pos: ExprPos::new(2, 5),
        };
        assert_eq!(expr.pos(), ExprPos::new(2, 5));
    }

    #[test]
    fn large_int_literals_render_as_reparsable_source() {
        let min = Expr::IntLiteral(i64::MIN as i128, Type::LongLong);
        assert_eq!(
            min.to_source(),
            "static_cast<long long>((-9223372036854775807LL - 1LL))"
        );
        let max = Expr::IntLiteral(u64::MAX as i128, Type::UnsignedLongLong);
        assert_eq!(
            max.to_source(),
            "static_cast<unsigned long long>(18446744073709551615ULL)"
        );
    }
}
