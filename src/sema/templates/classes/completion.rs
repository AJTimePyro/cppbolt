//! Formation and completion of class-template specializations.
//!
//! Formation builds the canonical identity of `name<args>`: the matched
//! declaration, folded non-type arguments, completed defaults and the
//! interned key. Completion is a separate request that selects a definition
//! and executes its body. A specialization can be named, and used as a
//! pointer or reference target, long before its definition is demanded.

use crate::ast::template::{TemplateClass, TemplateParam};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;
use crate::sema::*;

/// A class-template specialization whose head, arguments and identity are
/// formed. Completion is a separate request: forming `A<T>` does not execute
/// its body, and only a completion demand can.
pub(in crate::sema) struct FormedClassSpecialization {
    name: String,
    template_class: TemplateClass,
    template_params: Vec<TemplateParam>,
    key: super::identity::SpecializationKey,
    inst_name: String,
    effective_args: Vec<Type>,
}

impl Sema {
    /// Forms the identity of `name<args>`: looks up the head, folds non-type
    /// arguments, fills defaults and interns the canonical key. The body is
    /// not selected or executed here.
    pub(in crate::sema) fn form_class_specialization(
        &mut self,
        name: &str,
        args: &[Type],
        pos: (usize, usize),
    ) -> Result<FormedClassSpecialization, CompileError> {
        let (template_class, template_params, matched_key) =
            self.resolve_class_template(name, pos.0, pos.1)?;
        self.enter_class_formation(&matched_key, args, name, pos)?;
        let result = (|| {
            // A non-type argument spelled as a static const member of another
            // class template (`Trait<T>::value`) must be folded to its
            // constant value before argument-kind validation.
            let mut resolved_args = args.to_vec();
            self.resolve_nontype_template_args(&template_params, &mut resolved_args, pos)?;
            let effective_args =
                self.resolve_template_defaults(name, &template_params, &resolved_args, pos)?;
            let key = super::identity::SpecializationKey::new(&matched_key, &effective_args);
            self.record_formed_spellings(name, args, &key);
            Ok(FormedClassSpecialization {
                name: name.to_string(),
                template_class,
                template_params,
                inst_name: key.spelling().to_string(),
                key,
                effective_args,
            })
        })();
        self.forming_specializations.pop();
        result
    }

    /// Records the written and canonical spellings of a formed specialization
    /// so a later lookup by either reaches one definition. Both the written and
    /// the implicit-`std`-stripped forms are recorded because lookup may add or
    /// drop that qualifier.
    fn record_formed_spellings(
        &mut self,
        name: &str,
        args: &[Type],
        key: &super::identity::SpecializationKey,
    ) {
        let rendered_args = args
            .iter()
            .map(Type::to_c_type)
            .collect::<Vec<_>>()
            .join(", ");
        let written = format!("{name}<{rendered_args}>");
        let plain = format!("{}<{rendered_args}>", QualifiedName::new(name).plain());
        for spelling in [key.spelling(), written.as_str(), plain.as_str()] {
            self.record_specialization_spelling(spelling, key);
        }
    }

    /// Bounds recursive formation: the same head and argument vector cannot
    /// re-enter, and distinct growing instantiations hit a depth cap. This is
    /// separate from body recursion, whose state lives in `class_completion`.
    fn enter_class_formation(
        &mut self,
        matched_key: &str,
        args: &[Type],
        name: &str,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        const FORMATION_DEPTH_LIMIT: usize = 128;
        let reentered = self
            .forming_specializations
            .iter()
            .any(|(head, seen)| head == matched_key && seen.as_slice() == args);
        if reentered || self.forming_specializations.len() >= FORMATION_DEPTH_LIMIT {
            return Err(CompileError::new(
                format!("recursive class template identity: {name}"),
                pos.0,
                pos.1,
            ));
        }
        self.forming_specializations
            .push((matched_key.to_string(), args.to_vec()));
        Ok(())
    }

    /// Selects and executes the definition of a formed specialization, or
    /// returns its identity when that is already complete or in progress.
    pub(in crate::sema) fn complete_class_specialization(
        &mut self,
        formed: FormedClassSpecialization,
        (line, col): (usize, usize),
    ) -> Result<String, CompileError> {
        let FormedClassSpecialization {
            name,
            template_class,
            template_params,
            key,
            inst_name,
            effective_args,
        } = formed;
        if self.instantiation_depth >= 500 {
            return Err(CompileError::new(
                "template instantiation depth exceeded (limit: 500)",
                line,
                col,
            ));
        }
        if let Some((super::identity::ClassCompletion::Complete, spelling)) =
            self.class_completion.get(&key)
        {
            // A specialization has one registered definition. Another spelling
            // of the same identity resolves to it instead of a bare name that
            // has no layout or aliases.
            let spelling = spelling.clone();
            self.record_decl_class_instantiation(&spelling);
            return Ok(spelling);
        }
        // In-progress re-entry keeps the spelling check: key equality spans
        // spellings whose re-instantiation produces the diagnostic for an
        // invalid program. Adopting the key here needs error provenance in
        // dependent lookup first.
        if self.instantiation_stack.iter().any(|s| s == &inst_name) {
            return Ok(inst_name);
        }

        self.class_completion.insert(
            key.clone(),
            (
                super::identity::ClassCompletion::InProgress,
                inst_name.clone(),
            ),
        );
        self.instantiation_stack.push(inst_name.clone());
        self.instantiation_depth += 1;
        let snapshot = super::transaction::InstantiationSnapshot::capture(self);

        // The class body is analyzed in its own definition context. A
        // namespace alias being validated outside must not restrict lookup
        // inside the instantiated template.
        let alias_visibility = self.active_alias_visibility.take();
        let result = self
            .resolve_instantiation_target(
                super::registry::InstantiationTarget {
                    name: &name,
                    inst_name: &inst_name,
                    template_params: &template_params,
                    effective_args: &effective_args,
                    pos: (line, col),
                },
                template_class,
            )
            .and_then(|(target_class, mapping)| {
                self.execute_class_instantiation(&target_class, mapping, &inst_name, (line, col))
            });
        self.active_alias_visibility = alias_visibility;

        let finished = self.finish_class_instantiation(result, &inst_name, &key, snapshot)?;
        self.record_decl_class_instantiation(&finished);
        Ok(finished)
    }

    fn record_decl_class_instantiation(&mut self, inst_name: &str) {
        if self.in_decl_order_walk && !self.speculating {
            let plain = QualifiedName::new(inst_name).plain().to_string();
            self.decl_instantiated_classes.insert(inst_name.to_string());
            self.decl_instantiated_classes.insert(plain);
        }
    }

    fn finish_class_instantiation(
        &mut self,
        result: Result<(), CompileError>,
        inst_name: &str,
        key: &super::identity::SpecializationKey,
        snapshot: super::transaction::InstantiationSnapshot,
    ) -> Result<String, CompileError> {
        self.instantiation_stack.pop();
        self.instantiation_depth -= 1;
        match result {
            Ok(()) => {
                self.class_completion.insert(
                    key.clone(),
                    (
                        super::identity::ClassCompletion::Complete,
                        inst_name.to_string(),
                    ),
                );
                // Kept in sync for consumers that still compare spellings.
                self.instantiated_classes.insert(inst_name.to_string());
                Ok(inst_name.to_string())
            }
            Err(error) => {
                if self.speculating {
                    self.speculative_hard = true;
                }
                // The snapshot holds this specialization's in-progress entry,
                // so remove it after restoring.
                snapshot.restore(self);
                self.class_completion.remove(key);
                Err(error)
            }
        }
    }
}
