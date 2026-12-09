//! Propagation of deduced return types into registered method signatures.

use crate::sema::*;

impl Sema {
    /// Propagates a deduced free-function return type into the registered
    /// overload, which was recorded before the body was analyzed.
    pub(in crate::sema) fn update_registered_function_return_type(&mut self, f: &FunctionDecl) {
        let mangled = self.mangle_decl_name(&f.name, &f.params, f.qualifiers.is_variadic);
        for sigs in self.functions.values_mut() {
            for sig in sigs {
                if sig.mangled_name == mangled {
                    sig.return_type = f.return_type.clone();
                }
            }
        }
    }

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
