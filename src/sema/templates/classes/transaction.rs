//! Transactional state for class-template instantiation.
//!
//! Recursive lookup needs to see declarations as instantiation writes
//! them. Capture the affected tables before definition selection so a
//! failed instantiation can roll back those writes.
//!
//! Alias expansion during specialization formation happens before this
//! snapshot and survives rollback.

use crate::sema::*;

pub(in crate::sema) struct InstantiationSnapshot {
    struct_layouts: HashMap<String, StructLayout>,
    struct_order: Vec<String>,
    static_const_values: HashMap<String, i128>,
    struct_sizes: HashMap<String, usize>,
    struct_aligns: HashMap<String, usize>,
    global_vars: HashMap<String, VarSymbol>,
    functions: HashMap<String, Vec<FunctionSig>>,
    hidden_friends: HashMap<String, Vec<FunctionSig>>,
    hidden_friend_templates: HashMap<String, Vec<(FunctionDecl, Vec<TemplateParam>)>>,
    friend_classes: HashMap<String, Vec<String>>,
    type_aliases: HashMap<String, Type>,
    alias_templates: HashMap<String, (Vec<TemplateParam>, Type)>,
    alias_visibility: crate::sema::state::Shared<HashMap<String, AliasVisibility>>,
    synthesized_decls: crate::sema::state::Shared<Vec<Decl>>,
    class_templates:
        crate::sema::state::Shared<HashMap<String, (TemplateClass, Vec<TemplateParam>)>>,
    instantiated_class_definitions: crate::sema::state::Shared<HashMap<String, TemplateClass>>,
    variable_templates: HashMap<
        String,
        (
            Vec<TemplateParam>,
            crate::ast::types::Type,
            Option<crate::ast::expr::Expr>,
        ),
    >,
    variable_specializations: HashMap<
        String,
        Vec<crate::sema::templates::variables::instantiate::VariableSpecialization>,
    >,
    instantiated_variable_templates: HashSet<String>,
    instantiated_classes: HashSet<String>,
    class_completion: HashMap<crate::sema::templates::classes::SpecializationKey, String>,
    specialization_keys:
        HashMap<String, Option<crate::sema::templates::classes::SpecializationKey>>,
    instantiated_functions: HashSet<String>,
    pending_template_methods: crate::sema::state::Shared<HashMap<String, (String, FunctionDecl)>>,
    deferred_methods_len: usize,
    member_templates: crate::sema::state::Shared<HashMap<String, Vec<FunctionDecl>>>,
    structs_with_dtor: HashSet<String>,
    structs_with_move: HashSet<String>,
    range_for_counter: usize,
    lambda_counter: usize,
}

impl InstantiationSnapshot {
    pub(in crate::sema) fn capture(sema: &Sema) -> Self {
        Self {
            struct_layouts: sema.struct_layouts.clone(),
            struct_order: sema.struct_order.clone(),
            static_const_values: sema.static_const_values.clone(),
            struct_sizes: sema.struct_sizes.clone(),
            struct_aligns: sema.struct_aligns.clone(),
            global_vars: sema.global_vars.clone(),
            functions: sema.functions.clone(),
            hidden_friends: sema.hidden_friends.clone(),
            hidden_friend_templates: sema.hidden_friend_templates.clone(),
            friend_classes: sema.friend_classes.clone(),
            type_aliases: sema.type_aliases.clone(),
            alias_templates: sema.alias_templates.clone(),
            alias_visibility: sema.alias_visibility.clone(),
            synthesized_decls: sema.synthesized_decls.clone(),
            class_templates: sema.class_templates.clone(),
            instantiated_class_definitions: sema.instantiated_class_definitions.clone(),
            variable_templates: sema.variable_templates.clone(),
            variable_specializations: sema.variable_specializations.clone(),
            instantiated_variable_templates: sema.instantiated_variable_templates.clone(),
            instantiated_classes: sema.instantiated_classes.clone(),
            class_completion: sema.class_completion.clone(),
            specialization_keys: sema.specialization_keys.clone(),
            instantiated_functions: sema.instantiated_functions.clone(),
            pending_template_methods: sema.pending_template_methods.clone(),
            deferred_methods_len: sema.deferred_methods.len(),
            member_templates: sema.member_templates.clone(),
            structs_with_dtor: sema.structs_with_dtor.clone(),
            structs_with_move: sema.structs_with_move.clone(),
            range_for_counter: sema.range_for_counter,
            lambda_counter: sema.lambda_counter,
        }
    }

    pub(in crate::sema) fn restore(self, sema: &mut Sema) {
        sema.struct_layouts = self.struct_layouts;
        sema.struct_order = self.struct_order;
        sema.static_const_values = self.static_const_values;
        sema.struct_sizes = self.struct_sizes;
        sema.struct_aligns = self.struct_aligns;
        sema.global_vars = self.global_vars;
        sema.functions = self.functions;
        sema.hidden_friends = self.hidden_friends;
        sema.hidden_friend_templates = self.hidden_friend_templates;
        sema.friend_classes = self.friend_classes;
        sema.type_aliases = self.type_aliases;
        sema.alias_templates = self.alias_templates;
        sema.alias_visibility = self.alias_visibility;
        sema.synthesized_decls = self.synthesized_decls;
        sema.class_templates = self.class_templates;
        sema.instantiated_class_definitions = self.instantiated_class_definitions;
        sema.variable_templates = self.variable_templates;
        sema.variable_specializations = self.variable_specializations;
        sema.instantiated_variable_templates = self.instantiated_variable_templates;
        sema.instantiated_classes = self.instantiated_classes;
        sema.class_completion = self.class_completion;
        sema.specialization_keys = self.specialization_keys;
        sema.instantiated_functions = self.instantiated_functions;
        sema.pending_template_methods = self.pending_template_methods;
        sema.deferred_methods.truncate(self.deferred_methods_len);
        sema.member_templates = self.member_templates;
        // Rollback can drop registrations memoized probes relied on.
        sema.converting_ctor_cache.borrow_mut().clear();
        sema.structs_with_dtor = self.structs_with_dtor;
        sema.structs_with_move = self.structs_with_move;
        sema.range_for_counter = self.range_for_counter;
        sema.lambda_counter = self.lambda_counter;
    }
}
