//! Function signature type.

use crate::sema::*;

/// One overload after parameter adjustment.
///
/// For non-static methods, `param_types[0]` is the implicit `this` pointer.
#[derive(Debug, Clone)]
pub struct FunctionSig {
    pub name: String,
    pub mangled_name: String,
    pub return_type: Type,
    pub param_types: Vec<Type>,
    pub default_args: Vec<Option<Expr>>,
    pub is_static: bool,
    pub is_explicit: bool,
    pub ref_qualifier: RefQualifier,
    pub qualifiers: FunctionQualifiers,
    /// Class that declared this member; used to evaluate default arguments in
    /// the declaration's class scope.
    pub declaring_class: Option<String>,
}

impl FunctionSig {
    pub(crate) fn best_unary_operator<'a>(sigs: &'a [Self], operand: &Type) -> Option<&'a Self> {
        let operand = operand.strip_all_const();
        sigs.iter()
            .filter_map(|sig| {
                let param = sig.param_types.first()?;
                if param.strip_all_const() == operand {
                    Some((0, sig))
                } else if param.is_reference()
                    && param
                        .deref_type()
                        .is_some_and(|inner| inner.strip_all_const() == operand)
                {
                    Some((1, sig))
                } else {
                    None
                }
            })
            .min_by_key(|(score, _)| *score)
            .map(|(_, sig)| sig)
    }
}
