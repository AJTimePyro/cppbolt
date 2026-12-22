use super::*;

impl Sema {
    pub(super) fn pointer_assignable(
        &self,
        target: &Type,
        value: &Type,
        expr: Option<&Expr>,
    ) -> bool {
        if !target.strip_const().is_pointer() {
            return false;
        }
        if let Some(e) = expr
            && Self::is_null_pointer_constant(e)
        {
            return true;
        }
        if matches!(value.strip_const(), Type::Nullptr) {
            return true;
        }
        let target_decay = target.strip_const().decay_array();
        let value_decay = value.strip_const().decay_array();
        self.check_pointer_conversion(&target_decay, &value_decay)
    }

    pub fn check_pointer_conversion(&self, target: &Type, value: &Type) -> bool {
        let (levels_to, base_to) = decompose_pointer(target);
        let (levels_from, base_from) = decompose_pointer(value);

        if levels_to.is_empty() || levels_from.is_empty() {
            return false;
        }

        if levels_to.len() == 1 && base_to == &Type::Void {
            let from_pointee_const = levels_from[0];
            let to_pointee_const = levels_to[0];
            if from_pointee_const && !to_pointee_const {
                return false;
            }
            return true;
        }

        if levels_to.len() != levels_from.len() {
            return false;
        }

        let n = levels_to.len();
        for i in 0..n {
            let c_from = levels_from[i];
            let c_to = levels_to[i];
            if c_from && !c_to {
                return false;
            }
            if c_to && !c_from && levels_to[..i].iter().any(|&c| !c) {
                return false;
            }
        }

        if base_to == base_from {
            return true;
        }
        if n == 1
            && let (
                Type::Function {
                    return_type: ret_to,
                    param_types: params_to,
                    qualifiers: quals_to,
                },
                Type::Function {
                    return_type: ret_from,
                    param_types: params_from,
                    qualifiers: quals_from,
                },
            ) = (base_to, base_from)
        {
            if ret_to == ret_from && params_to == params_from {
                return !quals_to.is_noexcept || quals_from.is_noexcept;
            }
            return false;
        }
        if let (Type::Struct(base), Type::Struct(derived)) = (base_to, base_from) {
            let std_alias = QualifiedName::new(base).matches(QualifiedName::new(derived))
                && !(self.struct_order.contains(base) && self.struct_order.contains(derived));
            return std_alias || (n == 1 && self.base_conversion_ok(derived, base));
        }
        false
    }

    /// Classifies a valid pointer conversion by [over.ics.scs]/3 Table 13:
    /// a qualification adjustment has Exact Match rank, a pointer conversion
    /// has Conversion rank.
    pub fn pointer_conversion_rank(
        &self,
        target: &Type,
        value: &Type,
    ) -> Option<PointerConversionRank> {
        if !self.check_pointer_conversion(target, value) {
            return None;
        }
        let (levels_to, base_to) = decompose_pointer(target);
        let (levels_from, base_from) = decompose_pointer(value);
        let same_base = base_to == base_from
            || matches!((base_to, base_from), (Type::Struct(a), Type::Struct(b))
                if QualifiedName::new(a).matches(QualifiedName::new(b)))
            || matches!((base_to, base_from),
                (Type::Function { return_type: r1, param_types: p1, .. },
                 Type::Function { return_type: r2, param_types: p2, .. })
                    if r1 == r2 && p1 == p2);
        Some(if levels_to.len() == levels_from.len() && same_base {
            PointerConversionRank::Qualification
        } else {
            PointerConversionRank::Conversion
        })
    }
}
