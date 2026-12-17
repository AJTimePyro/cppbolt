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
    /// Records which declared classes have user-provided lifecycle methods.
    /// Called before template instantiation so a specialization containing a
    /// resource member can get its own synthesized destructor.
    pub(in crate::sema) fn seed_lifecycle_types(&mut self, program: &Program) {
        for decl in &program.declarations {
            if let Decl::StructDecl { name, methods, .. } = decl {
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
        let short = inst_name.rsplit("::").next().unwrap_or(inst_name);
        let has_user_ctor = methods
            .iter()
            .any(|m| m.name == inst_name || m.name == short);
        if !has_user_ctor && synthesize_default {
            let mut ctor =
                synthesized_special_member(inst_name, Type::Void, None, Vec::new(), Vec::new());
            let blocked = base_classes
                .iter()
                .any(|base| default_ctor_blocked(self, base, 0))
                || fields
                    .iter()
                    .any(|(_, ty, _)| type_default_ctor_blocked(self, ty, 0));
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
                let field_blocks = fields
                    .iter()
                    .any(|(_, ty, _)| type_ctor_status(ty, &any_ctor, &default_ctor).1);
                let mut ctor =
                    synthesized_special_member(name, Type::Void, None, Vec::new(), Vec::new());
                if base_blocks || field_blocks {
                    // [class.default.ctor]/5: the implicit constructor is
                    // declared but deleted when a subobject blocks it.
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
        // A synthesized default constructor is noexcept when every subobject's
        // default constructor is. Iterate to a fixed point for the same reason
        // as above: a class becomes nothrow once its dependencies do.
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

    /// The constructors a class inherits from `using Base::Base;`
    /// ([namespace.udecl]/16, [class.inhctor.init]/1). Copy/move and
    /// zero-parameter base constructors are not inherited.
    pub(in crate::sema) fn inherited_ctor_decls(
        &mut self,
        name: &str,
        inherited_ctor_bases: &[String],
        line: usize,
        col: usize,
    ) -> Result<Vec<FunctionDecl>, CompileError> {
        let mut ctors = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for base in inherited_ctor_bases {
            let canonical = self.canonical_class_name(base, Some(name));
            let base_short = QualifiedName::new(&canonical).class_short_name();
            let overloads = self.find_method_overloads_in_class(&canonical, base_short, false);
            for sig in overloads {
                if sig.param_types.len() <= 1
                    || sig.qualifiers.is_deleted
                    || self.deleted_functions.contains(&sig.mangled_name)
                {
                    continue;
                }
                if sig.param_types.len() == 2
                    && matches!(
                        sig.param_types[1].strip_reference().strip_const(),
                        Type::Struct(p)
                            if QualifiedName::new(p).matches(QualifiedName::new(&canonical))
                    )
                {
                    continue;
                }
                let params: Vec<Param> = sig
                    .param_types
                    .iter()
                    .skip(1)
                    .enumerate()
                    .map(|(i, ty)| Param {
                        name: format!("__p{i}"),
                        ty: ty.clone(),
                        default_val: sig.default_args.get(i + 1).cloned().flatten(),
                        is_pack: false,
                    })
                    .collect();
                let key = params
                    .iter()
                    .map(|p| p.ty.to_c_type())
                    .collect::<Vec<_>>()
                    .join(", ");
                if seen.contains(&key) {
                    return Err(CompileError::new(
                        format!("constructor inherited more than once by '{name}' is ambiguous"),
                        line,
                        col,
                    ));
                }
                seen.push(key);
                let args: Vec<Expr> = params
                    .iter()
                    .map(|p| Expr::Identifier(p.name.clone()))
                    .collect();
                let mut ctor = synthesized_special_member(
                    name,
                    Type::Void,
                    None,
                    Vec::new(),
                    vec![(canonical.clone(), args)],
                );
                ctor.params = params;
                ctors.push(ctor);
            }
        }
        Ok(ctors)
    }

    /// Declares inherited constructors for the classes of the program.
    pub(in crate::sema) fn synthesize_inherited_constructors(
        &mut self,
        program: &mut Program,
    ) -> Result<(), CompileError> {
        let mut registered: Vec<(String, FunctionDecl)> = Vec::new();
        for decl in &mut program.declarations {
            let Decl::StructDecl {
                name,
                inherited_ctor_bases,
                methods,
                line,
                col,
                ..
            } = decl
            else {
                continue;
            };
            if inherited_ctor_bases.is_empty() {
                continue;
            }
            let ctors = self.inherited_ctor_decls(name, inherited_ctor_bases, *line, *col)?;
            methods.extend(ctors.iter().cloned());
            registered.extend(ctors.into_iter().map(|c| (name.clone(), c)));
        }
        for (class, ctor) in registered {
            self.register_struct_method(&class, &ctor);
        }
        Ok(())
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
                    // Synthesized members do not suppress the implicit ones.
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

/// True when `name` cannot be default-initialized: its default constructor is
/// deleted, inaccessible, ambiguous, or absent while a subobject blocks it
/// ([class.default.ctor]/5).
pub(crate) fn default_ctor_blocked(sema: &Sema, name: &str, depth: usize) -> bool {
    if depth > 16 {
        return true;
    }
    if let Some(sig) = sema.find_any_constructor(name, &[]) {
        return sig.qualifiers.is_deleted || sema.deleted_functions.contains(&sig.mangled_name);
    }
    let Some(layout) = sema.struct_layouts.get(name) else {
        return false;
    };
    layout
        .base_classes
        .iter()
        .any(|base| default_ctor_blocked(sema, base, depth + 1))
        || layout
            .fields
            .iter()
            .any(|field| type_default_ctor_blocked(sema, &field.ty, depth + 1))
}

fn type_default_ctor_blocked(sema: &Sema, ty: &Type, depth: usize) -> bool {
    match ty.strip_const() {
        Type::Struct(name) => default_ctor_blocked(sema, name, depth),
        Type::Array(inner, _) | Type::DependentArray(inner, _) => {
            type_default_ctor_blocked(sema, inner, depth + 1)
        }
        _ => false,
    }
}

/// True when a value of `ty` owns a subobject with a destructor.
pub(crate) fn type_has_dtor(ty: &Type, structs_with_dtor: &HashSet<String>) -> bool {
    match ty.strip_const() {
        Type::Struct(name) => set_contains_type(structs_with_dtor, name),
        Type::Array(element, _) => type_has_dtor(element, structs_with_dtor),
        _ => false,
    }
}

/// Returns true when a value of `ty` owns a subobject with a move constructor.
pub(crate) fn type_has_move(ty: &Type, structs_with_move: &HashSet<String>) -> bool {
    match ty.strip_const() {
        Type::Struct(name) => set_contains_type(structs_with_move, name),
        Type::Array(element, _) => type_has_move(element, structs_with_move),
        _ => false,
    }
}

/// True when `name` declares a copy constructor that is deleted or
/// otherwise unavailable.
fn copy_ctor_deleted(sema: &Sema, name: &str) -> bool {
    let short = QualifiedName::new(name).class_short_name();
    // The `#copy` key is class-name-wide: a specialization shares the short
    // name with its primary template but does not inherit its members.
    let declares_ctors = sema
        .struct_layouts
        .get(name)
        .is_some_and(|layout| layout.has_user_declared_constructors);
    if declares_ctors
        && sema
            .deleted_functions
            .contains(&crate::name::copy_ctor_key(short))
    {
        return true;
    }
    let keys = [
        format!("{name}::{short}"),
        format!("std::{short}::{short}"),
        format!("{short}::{short}"),
    ];
    declares_ctors
        && keys.iter().any(|key| {
            sema.functions.get(key).is_some_and(|sigs| {
                sigs.iter().any(|sig| {
                    sig.param_types.len() == 2
                        && sig.param_types[1].is_lvalue_reference()
                        && matches!(
                            sig.param_types[1].deref_type().map(|t| t.strip_const()),
                            Some(Type::Struct(p))
                                if QualifiedName::new(p).matches(QualifiedName::new(name))
                        )
                        && (sig.qualifiers.is_deleted
                            || sema.deleted_functions.contains(&sig.mangled_name))
                })
            })
        })
}

/// True when copying `ty` would select a deleted copy constructor.
pub(crate) fn type_copy_blocked(sema: &Sema, ty: &Type, depth: usize) -> bool {
    if depth > 32 {
        return true;
    }
    match ty.strip_reference().strip_const() {
        Type::Array(element, _) => type_copy_blocked(sema, element, depth + 1),
        Type::Struct(name) => {
            if copy_ctor_deleted(sema, name) {
                return true;
            }
            let Some(layout) = sema.struct_layouts.get(name) else {
                return false;
            };
            layout
                .fields
                .iter()
                .any(|field| type_copy_blocked(sema, &field.ty, depth + 1))
                || layout
                    .base_classes
                    .iter()
                    .any(|base| type_copy_blocked(sema, &Type::Struct(base.clone()), depth + 1))
        }
        _ => false,
    }
}

/// True when moving `ty` would select a deleted move constructor, or a
/// deleted copy constructor when no move constructor exists.
pub(crate) fn type_move_blocked(sema: &Sema, ty: &Type, depth: usize) -> bool {
    if depth > 32 {
        return true;
    }
    let Type::Struct(name) = ty.strip_reference().strip_const() else {
        return match ty.strip_reference().strip_const() {
            Type::Array(element, _) => type_move_blocked(sema, element, depth + 1),
            _ => false,
        };
    };
    let short = QualifiedName::new(name).class_short_name();
    if sema
        .deleted_functions
        .contains(&crate::name::move_ctor_key(short))
    {
        return true;
    }
    let has_move = set_contains_type(&sema.structs_with_move, name)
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
            });
    if !has_move && type_copy_blocked(sema, ty, depth) {
        return true;
    }
    let Some(layout) = sema.struct_layouts.get(name) else {
        return false;
    };
    layout
        .fields
        .iter()
        .any(|field| type_move_blocked(sema, &field.ty, depth + 1))
        || layout
            .base_classes
            .iter()
            .any(|base| type_move_blocked(sema, &Type::Struct(base.clone()), depth + 1))
}

pub(crate) use super::implicit_copy_move::{
    synthesize_copy_operations, synthesize_move_operations,
};
