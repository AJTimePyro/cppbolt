//! [over.ics.rank] comparison of argument conversion sequences.

use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::name::QualifiedName;
use crate::sema::*;

/// Tie-breaker for a parameter bound by reference ([over.ics.rank] p3.2).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::sema) enum RefBinding {
    ConstLvalue,
    Rvalue,
    Lvalue,
}

/// One argument's conversion sequence, comparable across candidates.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::sema) struct IcsConversion {
    /// Lower is better: exact match first, then the `score_argument` ladder.
    rank: u8,
    /// Set when a reference binds directly to the argument type.
    binding: Option<RefBinding>,
}

impl IcsConversion {
    /// Orders two sequences for the same argument; `Less` means `self` wins.
    pub(in crate::sema) fn compare(self, other: Self) -> std::cmp::Ordering {
        match self.rank.cmp(&other.rank) {
            std::cmp::Ordering::Equal => match (self.binding, other.binding) {
                // Tie-breakers apply only when both are reference bindings:
                // the less cv-qualified binding wins, and an rvalue reference
                // beats an lvalue reference to an rvalue.
                (Some(a), Some(b)) => b.cmp(&a),
                _ => std::cmp::Ordering::Equal,
            },
            ord => ord,
        }
    }
}

/// True when `a` is at least as good as `b` on every argument and better on one.
pub(in crate::sema) fn ics_dominates(a: &[IcsConversion], b: &[IcsConversion]) -> bool {
    let mut strictly_better = false;
    for (x, y) in a.iter().zip(b.iter()) {
        match x.compare(*y) {
            std::cmp::Ordering::Greater => return false,
            std::cmp::Ordering::Less => strictly_better = true,
            std::cmp::Ordering::Equal => {}
        }
    }
    strictly_better
}

fn same_deduced_type(a: &Type, b: &Type) -> bool {
    match (a, b) {
        (Type::Struct(x), Type::Struct(y)) => QualifiedName::new(x).matches(QualifiedName::new(y)),
        _ => a == b,
    }
}

/// Spells template instances as concrete struct names so both sides of a
/// reference binding compare equal.
pub(in crate::sema) fn normalize(ty: &Type) -> Type {
    match ty {
        Type::TemplateInstance { .. } => Type::Struct(ty.to_c_type()),
        Type::Const(inner) => Type::Const(Box::new(normalize(inner))),
        Type::Reference(inner) => Type::Reference(Box::new(normalize(inner))),
        Type::RvalueReference(inner) => Type::RvalueReference(Box::new(normalize(inner))),
        Type::Pointer(inner) => Type::Pointer(Box::new(normalize(inner))),
        _ => ty.clone(),
    }
}

impl Sema {
    /// Classifies one argument conversion for CTAD ranking. `None` when the
    /// argument does not convert to the parameter.
    pub(in crate::sema) fn ctad_ics(
        &self,
        i: usize,
        p: &Type,
        arg_ty: &Type,
        arg_expr: Option<&Expr>,
    ) -> Option<IcsConversion> {
        let rank_p = normalize(p);
        let rank_arg = normalize(arg_ty);
        let score = self.score_argument(i, &rank_p, &rank_arg, arg_expr).ok()?;
        let mut rank = score as u8;
        let mut binding = None;
        if let Type::Reference(inner) | Type::RvalueReference(inner) = &rank_p {
            let referred = inner.strip_const();
            let arg = rank_arg.strip_reference().strip_const();
            if same_deduced_type(referred, arg) {
                rank = 0;
                binding = Some(match &rank_p {
                    Type::RvalueReference(_) => RefBinding::Rvalue,
                    _ if inner.is_const() => RefBinding::ConstLvalue,
                    _ => RefBinding::Lvalue,
                });
            }
        }
        Some(IcsConversion { rank, binding })
    }
}
