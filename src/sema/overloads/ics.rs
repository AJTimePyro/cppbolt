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

#[derive(Clone, PartialEq)]
pub(in crate::sema) struct IcsConversion {
    /// Lower is better: exact match first, then the `score_argument` ladder.
    rank: u8,
    /// Set when a reference binds directly to the argument type.
    binding: Option<RefBinding>,
    /// cv-qualification signature and base type of a pointer parameter,
    /// used by the [over.ics.rank]/3.2.5 tie-break.
    signature: Option<(Vec<bool>, Type)>,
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

    /// [over.ics.rank]/3.2.5: for pointer conversions to similar types, the
    /// target whose cv signature is a proper subset is better.
    fn compare_signature(self, other: Self) -> std::cmp::Ordering {
        let (Some((a, a_base)), Some((b, b_base))) = (self.signature, other.signature) else {
            return std::cmp::Ordering::Equal;
        };
        if a.len() != b.len() || !same_deduced_type(&a_base, &b_base) {
            return std::cmp::Ordering::Equal;
        }
        let subset_ab = a.iter().zip(&b).all(|(x, y)| !*x || *y);
        let subset_ba = b.iter().zip(&a).all(|(y, x)| !*y || *x);
        match (subset_ab, subset_ba) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        }
    }
}

/// True when `a` is at least as good as `b` on every argument and better on one.
pub(in crate::sema) fn ics_dominates(a: &[IcsConversion], b: &[IcsConversion]) -> bool {
    let mut strictly_better = false;
    for (x, y) in a.iter().zip(b.iter()) {
        match x.clone().compare(y.clone()) {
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
        Some(IcsConversion {
            rank,
            binding,
            signature: None,
        })
    }

    /// Orders two candidates that tied on their total score using the
    /// cv-signature tie-break of [over.ics.rank]/3.2.5. `Less` means
    /// `challenger` is better than `current`.
    pub(in crate::sema) fn compare_tied_pointer_candidates(
        &self,
        current: &FunctionSig,
        challenger: &FunctionSig,
        arg_types: &[Type],
    ) -> std::cmp::Ordering {
        let a = self.candidate_signature_ics(current, arg_types);
        let b = self.candidate_signature_ics(challenger, arg_types);
        if signature_dominates(&a, &b) {
            std::cmp::Ordering::Greater
        } else if signature_dominates(&b, &a) {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    }

    fn candidate_signature_ics(&self, sig: &FunctionSig, arg_types: &[Type]) -> Vec<IcsConversion> {
        arg_types
            .iter()
            .enumerate()
            .map(|(i, arg)| IcsConversion {
                rank: 0,
                binding: None,
                signature: sig.param_types.get(i).and_then(|param| {
                    let param = param.strip_reference().strip_const().decay_array();
                    let arg = arg.strip_reference().strip_const().decay_array();
                    if !matches!(param, Type::Pointer(_)) || !matches!(arg, Type::Pointer(_)) {
                        return None;
                    }
                    let (levels, base) = crate::sema::decompose_pointer(&param);
                    Some((levels, base.clone()))
                }),
            })
            .collect()
    }
}

/// True when `a` is at least as good as `b` on every argument and better on
/// one, comparing ranks and then cv signatures.
fn signature_dominates(a: &[IcsConversion], b: &[IcsConversion]) -> bool {
    let mut strictly_better = false;
    for (x, y) in a.iter().zip(b.iter()) {
        match x.clone().compare(y.clone()) {
            std::cmp::Ordering::Greater => return false,
            std::cmp::Ordering::Less => strictly_better = true,
            std::cmp::Ordering::Equal => match x.clone().compare_signature(y.clone()) {
                std::cmp::Ordering::Greater => return false,
                std::cmp::Ordering::Less => strictly_better = true,
                std::cmp::Ordering::Equal => {}
            },
        }
    }
    strictly_better
}
