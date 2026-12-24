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
        self.pointer_conversion_rank(&target_decay, &value_decay)
            .is_some()
    }

    /// Classifies a valid pointer conversion by [over.ics.scs]/3 Table 13.
    pub fn pointer_conversion_rank(
        &self,
        target: &Type,
        value: &Type,
    ) -> Option<PointerConversionRank> {
        use PointerConversionRank::{Conversion, Qualification};

        let (levels_to, base_to) = decompose_pointer(target);
        let (levels_from, base_from) = decompose_pointer(value);

        if levels_to.is_empty() || levels_from.is_empty() {
            return None;
        }

        if levels_to.len() == 1 && base_to == &Type::Void {
            let from_pointee_const = levels_from[0];
            let to_pointee_const = levels_to[0];
            if from_pointee_const && !to_pointee_const {
                return None;
            }
            return Some(if levels_from.len() == 1 && base_from == base_to {
                Qualification
            } else {
                Conversion
            });
        }

        if levels_to.len() != levels_from.len() {
            return None;
        }

        let n = levels_to.len();
        for i in 0..n {
            let c_from = levels_from[i];
            let c_to = levels_to[i];
            if c_from && !c_to {
                return None;
            }
            if c_to && !c_from && levels_to[..i].iter().any(|&c| !c) {
                return None;
            }
        }

        if base_to == base_from {
            return Some(Qualification);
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
            return (ret_to == ret_from
                && params_to == params_from
                && (!quals_to.is_noexcept || quals_from.is_noexcept))
                .then_some(Qualification);
        }
        if let (Type::Struct(base), Type::Struct(derived)) = (base_to, base_from) {
            let matching_names = QualifiedName::new(base).matches(QualifiedName::new(derived));
            let std_alias = matching_names
                && !(self.struct_order.contains(base) && self.struct_order.contains(derived));
            if std_alias || (n == 1 && self.base_conversion_ok(derived, base)) {
                return Some(if matching_names {
                    Qualification
                } else {
                    Conversion
                });
            }
        }
        None
    }
}
