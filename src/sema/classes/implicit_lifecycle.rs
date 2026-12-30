use super::deleted_members::{
    copy_ctor_deleted, type_default_ctor_blocked, type_has_dtor, type_has_move,
};
use super::implicit_copy_move::synthesized_special_member;
use crate::collections::HashSet;
use crate::sema::*;

fn has_dtor_subobject(fields: &[StructFieldDecl], bases: &[String], set: &HashSet<String>) -> bool {
    fields.iter().any(|(_, ty, _)| type_has_dtor(ty, set))
        || bases.iter().any(|base| set_contains_type(set, base))
}

pub(crate) fn insert_type_aliases(set: &mut HashSet<String>, name: &str) {
    set.insert(name.to_string());
    if let Some(short) = name.rsplit("::").next() {
        set.insert(short.to_string());
    }
    let qualified = QualifiedName::new(name);
    set.insert(qualified.std_name().into_owned());
    set.insert(qualified.plain().to_string());
}

/// True when default-constructing `ty` cannot throw, using the constructors
/// already registered for each subobject.
fn type_nothrow_default_ctor(sema: &Sema, ty: &Type, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    match ty.strip_reference().strip_const() {
        Type::Struct(name) => match sema.find_any_constructor(name, &[]) {
            Some(sig) => sig.qualifiers.is_noexcept,
            None => !sema
                .struct_layouts
                .get(name)
                .is_some_and(|layout| layout.has_user_declared_constructors),
        },
        Type::Array(inner, _) | Type::DependentArray(inner, _) => {
            type_nothrow_default_ctor(sema, inner, depth + 1)
        }
        _ => true,
    }
}

/// True when default-constructing `ty` cannot throw. Class types are nothrow
/// only once recorded in `nothrow`; scalars, pointers and references are.
fn type_nothrow_default(ty: &Type, nothrow: &HashSet<String>) -> bool {
    match ty.strip_reference().strip_const() {
        Type::Struct(name) => set_contains_type(nothrow, name),
        Type::Array(inner, _) | Type::DependentArray(inner, _) => {
            type_nothrow_default(inner, nothrow)
        }
        _ => true,
    }
}

pub(crate) fn set_contains_type(set: &HashSet<String>, name: &str) -> bool {
    if set.contains(name) {
        return true;
    }
    if let Some(short) = name.rsplit("::").next()
        && set.contains(short)
    {
        return true;
    }
    let qualified = QualifiedName::new(name);
    set.contains(qualified.std_name().as_ref()) || set.contains(qualified.plain())
}

impl Sema {
    fn record_deleted_move_constructor(&mut self, name: &str, methods: &[FunctionDecl]) {
        let short = QualifiedName::new(name).class_short_name();
        if methods.iter().any(|method| {
            method.qualifiers.is_deleted
                && (method.name == short || method.name == name)
                && crate::ast::decl::is_move_ctor(short, &method.params)
        }) {
            self.deleted_functions
                .insert(crate::name::move_ctor_key(&format!("{name}::{short}")));
        }
    }

    /// Records which declared classes have user-provided lifecycle methods.
    /// Called before template instantiation so a specialization containing a
    /// resource member can get its own synthesized destructor.
    pub(in crate::sema) fn seed_lifecycle_types(&mut self, program: &Program) {
        for decl in &program.declarations {
            if let Decl::StructDecl { name, methods, .. } = decl {
                self.record_deleted_move_constructor(name, methods);
                if methods.iter().any(|m| m.name.starts_with('~')) {
                    insert_type_aliases(&mut self.structs_with_dtor, name);
                }
                let short = name.rsplit("::").next().unwrap_or(name.as_str());
                if methods.iter().any(|m| {
                    (m.name == *name || m.name == short)
                        && m.params.len() == 1
                        && m.params[0].ty.is_rvalue_reference()
                }) {
                    insert_type_aliases(&mut self.structs_with_move, name);
                }
            }
        }
    }

    pub(in crate::sema) fn synthesize_destructors(&mut self, program: &mut Program) {
        self.seed_lifecycle_types(program);

        for decl in &mut program.declarations {
            if let Decl::StructDecl {
                name,
                base_classes,
                fields,
                methods,
                ..
            } = decl
            {
                // Alias-named bases must resolve to their canonical type before
                // deciding whether this class needs a synthesized destructor.
                let bases: Vec<String> = base_classes
                    .iter()
                    .map(|b| self.canonical_class_name(b, Some(name)))
                    .collect();
                self.synthesize_instantiation_lifecycle(name, &bases, fields, methods, false);
            }
        }
    }

    /// Synthesizes the implicit special members of an instantiated record.
    /// `synthesize_default` is false for the plain-program pass, where the
    /// fixed-point constructor synthesis ([`Self::synthesize_constructors`])
    /// decides deletedness with the declared-constructor sets.
    pub(crate) fn synthesize_instantiation_lifecycle(
        &mut self,
        inst_name: &str,
        base_classes: &[String],
        fields: &[StructFieldDecl],
        methods: &mut Vec<FunctionDecl>,
        synthesize_default: bool,
    ) {
        self.record_deleted_move_constructor(inst_name, methods);
        super::implicit_copy_move::synthesize_defaulted_methods(
            inst_name,
            base_classes,
            fields,
            methods,
        );
        let has_custom_dtor = methods
            .iter()
            .any(|m| m.name.starts_with('~') && !m.qualifiers.is_implicit);
        if has_custom_dtor {
            insert_type_aliases(&mut self.structs_with_dtor, inst_name);
        }
        let has_dtor_members = has_dtor_subobject(fields, base_classes, &self.structs_with_dtor);
        if has_dtor_members {
            insert_type_aliases(&mut self.structs_with_dtor, inst_name);
        }
        if synthesize_default {
            self.synthesize_implicit_default_ctor(inst_name, base_classes, fields, methods);
        }
        let has_move_members = fields
            .iter()
            .any(|(_, ty, _)| type_has_move(ty, &self.structs_with_move))
            || base_classes
                .iter()
                .any(|b| set_contains_type(&self.structs_with_move, b));
        // A member whose copy or move constructor is deleted makes the
        // corresponding implicit constructor of this class deleted
        // ([class.copy.ctor]/10), so no body is synthesized for it.
        let copy_blocked = fields
            .iter()
            .any(|(_, ty, _)| type_copy_blocked(self, ty, 0))
            || base_classes
                .iter()
                .any(|b| type_copy_blocked(self, &Type::Struct(b.clone()), 0));
        let move_blocked = fields
            .iter()
            .any(|(_, ty, _)| type_move_blocked(self, ty, 0))
            || base_classes
                .iter()
                .any(|b| type_move_blocked(self, &Type::Struct(b.clone()), 0));
        if has_dtor_members || has_custom_dtor || has_move_members {
            if !move_blocked {
                synthesize_move_operations(inst_name, base_classes, fields, methods);
            }
            if !copy_blocked {
                synthesize_copy_operations(inst_name, base_classes, fields, methods);
            }
            insert_type_aliases(&mut self.structs_with_move, inst_name);
        }
        // Pushed after the move/copy synthesis: only a user-declared destructor
        // suppresses the implicit move operations ([class.copy.ctor]/8), while
        // a synthesized one must still exist for subobject destruction.
        if has_dtor_members && !has_custom_dtor {
            let dtor_name = format!("~{}", inst_name);
            let mut dtor =
                synthesized_special_member(&dtor_name, Type::Void, None, Vec::new(), Vec::new());
            dtor.qualifiers.is_noexcept = true;
            methods.push(dtor);
        }
    }

    /// Declares the implicit default constructor of an instantiated record,
    /// deleted when a subobject blocks it.
    fn synthesize_implicit_default_ctor(
        &mut self,
        inst_name: &str,
        base_classes: &[String],
        fields: &[StructFieldDecl],
        methods: &mut Vec<FunctionDecl>,
    ) {
        let short = inst_name.rsplit("::").next().unwrap_or(inst_name);
        if methods
            .iter()
            .any(|m| m.name == inst_name || m.name == short)
        {
            return;
        }
        let mut ctor =
            synthesized_special_member(inst_name, Type::Void, None, Vec::new(), Vec::new());
        let blocked = base_classes
            .iter()
            .any(|base| default_ctor_blocked(self, base, 0))
            || fields.iter().any(|(_, ty, init)| {
                // NSDMI'd fields don't block ([class.default.ctor]/5).
                init.is_none() && type_default_ctor_blocked(self, ty, 0)
            });
        if blocked {
            // [class.default.ctor]/5.6: keep the member declared but
            // deleted so the traits and overload resolution see it.
            ctor.qualifiers.is_deleted = true;
        } else {
            ctor.qualifiers.is_noexcept = base_classes
                .iter()
                .all(|base| type_nothrow_default_ctor(self, &Type::Struct(base.clone()), 0))
                && fields
                    .iter()
                    .all(|(_, ty, _)| type_nothrow_default_ctor(self, ty, 0));
        }
        methods.push(ctor);
    }

    pub(in crate::sema) fn synthesize_constructors(&mut self, program: &mut Program) {
        // A default constructor is synthesized for classes without explicit
        // constructors unless blocked by subobject constructors. Iterate to a
        // fixed point so a class becomes constructible once its dependencies do.
        let (mut any_ctor, mut default_ctor) = self.collect_explicit_constructors(program);

        loop {
            let mut changed = false;
            for decl in &mut program.declarations {
                let Decl::StructDecl {
                    name,
                    base_classes,
                    fields,
                    methods,
                    ..
                } = decl
                else {
                    continue;
                };
                if set_contains_type(&any_ctor, name) {
                    continue;
                }
                let short = name.rsplit("::").next().unwrap_or(name.as_str());
                let has_ctor = methods
                    .iter()
                    .any(|m| (m.name == *name || m.name == short) && !m.qualifiers.is_implicit);
                if has_ctor {
                    continue;
                }

                let base_blocks = base_classes.iter().any(|base| {
                    set_contains_type(&any_ctor, base) && !set_contains_type(&default_ctor, base)
                });
                let field_blocks = fields.iter().any(|(_, ty, init)| {
                    // NSDMI'd fields don't block ([class.default.ctor]/5).
                    init.is_none() && type_ctor_status(ty, &any_ctor, &default_ctor).1
                });
                let mut ctor =
                    synthesized_special_member(name, Type::Void, None, Vec::new(), Vec::new());
                if base_blocks || field_blocks {
                    ctor.qualifiers.is_deleted = true;
                    insert_type_aliases(&mut any_ctor, name);
                } else {
                    insert_type_aliases(&mut any_ctor, name);
                    insert_type_aliases(&mut default_ctor, name);
                }
                methods.push(ctor);
                changed = true;
            }
            if !changed {
                break;
            }
        }
        self.mark_nothrow_default_constructors(program);
    }

    /// Marks synthesized default constructors `noexcept` when every
    /// subobject's default constructor is. Runs again after template
    /// instantiation, which creates specializations after the first pass.
    pub(in crate::sema) fn mark_nothrow_default_constructors(&mut self, program: &mut Program) {
        // Iterate to a fixed point because a class becomes nothrow only
        // after all of its subobjects do.
        let mut nothrow_default = HashSet::default();
        loop {
            let mut changed = false;
            for decl in &mut program.declarations {
                let Decl::StructDecl {
                    name,
                    base_classes,
                    fields,
                    methods,
                    ..
                } = decl
                else {
                    continue;
                };
                if set_contains_type(&nothrow_default, name) {
                    continue;
                }
                let subobjects_nothrow = base_classes
                    .iter()
                    .all(|base| set_contains_type(&nothrow_default, base))
                    && fields
                        .iter()
                        .all(|(_, ty, _)| type_nothrow_default(ty, &nothrow_default));
                if !subobjects_nothrow {
                    continue;
                }
                let short = name.rsplit("::").next().unwrap_or(name.as_str());
                let found = methods
                    .iter_mut()
                    .find(|m| (m.name == *name || m.name == short) && m.params.is_empty());
                if let Some(ctor) = found
                    && (ctor.qualifiers.is_noexcept || ctor.line == 0)
                {
                    ctor.qualifiers.is_noexcept = true;
                    let mangled = self.mangle_func_decl(ctor);
                    for sigs in self.functions.values_mut() {
                        for sig in sigs.iter_mut().filter(|sig| sig.mangled_name == mangled) {
                            sig.qualifiers.is_noexcept = true;
                        }
                    }
                    insert_type_aliases(&mut nothrow_default, name);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Collects the classes that declare a constructor, and those whose
    /// constructor takes no arguments.
    fn collect_explicit_constructors(
        &self,
        program: &Program,
    ) -> (HashSet<String>, HashSet<String>) {
        let mut any_ctor = HashSet::default();
        let mut default_ctor = HashSet::default();
        for decl in &program.declarations {
            if let Decl::StructDecl { name, methods, .. } = decl {
                let short = name.rsplit("::").next().unwrap_or(name.as_str());
                for m in methods {
                    if m.qualifiers.is_implicit {
                        continue;
                    }
                    if m.name == *name || m.name == short {
                        insert_type_aliases(&mut any_ctor, name);
                        if m.params.is_empty() && !m.qualifiers.is_deleted {
                            insert_type_aliases(&mut default_ctor, name);
                        }
                    }
                }
            }
        }

        (any_ctor, default_ctor)
    }
}

/// Reports whether a field/base type needs a synthesized default constructor
/// and whether an existing non-default constructor blocks synthesis.
fn type_ctor_status(
    ty: &Type,
    any_ctor: &HashSet<String>,
    default_ctor: &HashSet<String>,
) -> (bool, bool) {
    match ty.strip_const() {
        Type::Struct(name) => (
            set_contains_type(default_ctor, name),
            set_contains_type(any_ctor, name) && !set_contains_type(default_ctor, name),
        ),
        Type::Array(element, _) => type_ctor_status(element, any_ctor, default_ctor),
        _ => (false, false),
    }
}

/// The blocked copy and move status of one class. The two are different
/// predicates of the same walk, so one memo entry holds both.
#[derive(Debug, Clone, Copy, Default)]
struct LifecycleInfo {
    copy_blocked: bool,
    move_blocked: bool,
}

/// True when copying `ty` would select a deleted copy constructor.
pub(crate) fn type_copy_blocked(sema: &Sema, ty: &Type, depth: usize) -> bool {
    let mut memo = crate::collections::HashMap::default();
    lifecycle_info(sema, ty, depth, &mut memo).copy_blocked
}

/// True when moving `ty` would select a deleted move constructor, or a
/// deleted copy constructor when no move constructor exists.
pub(crate) fn type_move_blocked(sema: &Sema, ty: &Type, depth: usize) -> bool {
    let mut memo = crate::collections::HashMap::default();
    lifecycle_info(sema, ty, depth, &mut memo).move_blocked
}

/// Blocked copy/move status of `ty`, memoized per class for one top-level
/// call: on a repeated diamond the unmemoized recursion visits every
/// subobject path.
/// The depth limit conservatively marks both operations blocked. A parent can
/// memoize that result when one of its subobjects crosses the limit.
fn lifecycle_info(
    sema: &Sema,
    ty: &Type,
    depth: usize,
    memo: &mut crate::collections::HashMap<String, LifecycleInfo>,
) -> LifecycleInfo {
    if depth > 32 {
        return LifecycleInfo {
            copy_blocked: true,
            move_blocked: true,
        };
    }
    match ty.strip_reference().strip_const() {
        Type::Array(element, _) => lifecycle_info(sema, element, depth + 1, memo),
        Type::Struct(name) => struct_lifecycle_info(sema, name, depth, memo),
        _ => LifecycleInfo::default(),
    }
}

fn struct_lifecycle_info(
    sema: &Sema,
    name: &str,
    depth: usize,
    memo: &mut crate::collections::HashMap<String, LifecycleInfo>,
) -> LifecycleInfo {
    if let Some(&info) = memo.get(name) {
        return info;
    }
    let short = QualifiedName::new(name).class_short_name();
    let move_deleted = sema
        .deleted_functions
        .contains(&crate::name::move_ctor_key(&format!("{name}::{short}")));
    let mut info = LifecycleInfo {
        copy_blocked: copy_ctor_deleted(sema, name),
        move_blocked: move_deleted,
    };
    let has_move = !move_deleted
        && (set_contains_type(&sema.structs_with_move, name)
            || sema
                .functions
                .get(&format!("{name}::{short}"))
                .is_some_and(|sigs| {
                    sigs.iter().any(|sig| {
                        sig.param_types.len() == 2
                            && sig.param_types[1].is_rvalue_reference()
                            && !sig.qualifiers.is_deleted
                            && !sema.deleted_functions.contains(&sig.mangled_name)
                    })
                }));
    if let Some(layout) = sema.struct_layouts.get(name) {
        for field in &layout.fields {
            let field_info = lifecycle_info(sema, &field.ty, depth + 1, memo);
            info.copy_blocked |= field_info.copy_blocked;
            info.move_blocked |= field_info.move_blocked;
        }
        for base in &layout.base_classes {
            let base_info = lifecycle_info(sema, &Type::Struct(base.clone()), depth + 1, memo);
            info.copy_blocked |= base_info.copy_blocked;
            info.move_blocked |= base_info.move_blocked;
        }
    }
    info.move_blocked |= !has_move && info.copy_blocked;
    if depth < 32 {
        memo.insert(name.to_string(), info);
    }
    info
}

pub(crate) use super::implicit_copy_move::{
    synthesize_copy_operations, synthesize_move_operations,
};
