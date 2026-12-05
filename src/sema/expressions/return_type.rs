//! Propagation of deduced return types into registered method signatures.

use crate::sema::*;

impl Sema {
    /// Propagates a deduced `auto` return type into the registered overload.
    /// Registration runs before bodies are analyzed, so the signature still
    /// holds `Type::Auto` when the method is first called from another body.
    pub(in crate::sema) fn update_registered_method_return_type(
        &mut self,
        class_name: &str,
        m: &FunctionDecl,
    ) {
        let params = Self::method_parameters(class_name, m);
        let mangled = self.mangle_method(
            &format!("{}::{}", class_name, m.name),
            &params,
            m.ref_qualifier,
            m.qualifiers.is_variadic,
        );
        for sigs in self.functions.values_mut() {
            for sig in sigs {
                if sig.mangled_name == mangled {
                    sig.return_type = m.return_type.clone();
                }
            }
        }
    }
}
