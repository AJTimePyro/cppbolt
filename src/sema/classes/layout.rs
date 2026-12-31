use super::layout_types::LayoutAccumulator;
use crate::sema::*;

struct LayoutAssembly {
    bases: Vec<String>,
    virtual_bases: Vec<String>,
    virtual_base_offsets: Vec<(String, usize)>,
    nonvirtual_size: usize,
    vbptr_offset: Option<usize>,
    has_vtable: bool,
    acc: LayoutAccumulator,
    vtables: Vec<VTableInfo>,
    dropped_vtables: Vec<VTableInfo>,
}

impl Sema {
    /// Computes field offsets, base-subobject offset, and vtable slot order.
    ///
    /// The parser permits at most one base class, so layout handles one base
    /// subobject. A single polymorphic base contributes the vtable.
    fn check_final_bases(
        &self,
        bases: &[String],
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        for base in bases {
            if self
                .struct_layouts
                .get(base.as_str())
                .is_some_and(|layout| layout.is_final)
            {
                return Err(CompileError::new(
                    format!("cannot derive from final class '{}'", base),
                    line,
                    col,
                ));
            }
        }
        // An implicitly declared destructor overrides the base destructor, so
        // deriving from a class with a final virtual destructor is ill-formed
        // even when the derived class declares no destructor.
        if bases
            .iter()
            .filter_map(|base| self.struct_layouts.get(base.as_str()))
            .any(|layout| layout.final_methods.iter().any(|key| key.is_destructor()))
        {
            return Err(CompileError::new(
                format!(
                    "cannot derive from class '{}' with a final destructor",
                    bases[0]
                ),
                line,
                col,
            ));
        }
        Ok(())
    }

    fn collect_final_methods(&self, methods: &[FunctionDecl], bases: &[String]) -> Vec<VirtualKey> {
        methods
            .iter()
            .filter(|m| m.qualifiers.is_final)
            .map(|m| VirtualKey::from_decl(self, m))
            .chain(
                bases
                    .iter()
                    .filter_map(|base| self.struct_layouts.get(base.as_str()))
                    .flat_map(|layout| layout.final_methods.iter().cloned()),
            )
            .collect()
    }

    fn collect_inherited_virtuals(&self, bases: &[String]) -> Vec<(String, VirtualKey)> {
        bases
            .iter()
            .filter_map(|base| {
                self.struct_layouts
                    .get(base.as_str())
                    .map(|layout| (base, layout))
            })
            .flat_map(|(base, layout)| {
                // Dropped (cell-colliding) tables contribute their keys so
                // overrides of secondary-base virtuals validate; they do
                // not seed primary-table slots.
                let dropped_keys = layout
                    .dropped_vtables
                    .iter()
                    .flat_map(|t| {
                        t.slots
                            .iter()
                            .filter(|s| !s.is_deleting_dtor)
                            .map(move |s| (t.owner.clone(), s.key.clone()))
                    })
                    .collect::<Vec<_>>();
                layout
                    .vtable_slots
                    .iter()
                    .filter(|key| key.name != "__deleting_dtor")
                    .map(move |key| (base.clone(), key.clone()))
                    .chain(dropped_keys)
            })
            .collect()
    }

    fn has_virtual_own(&self, methods: &[FunctionDecl], keys: &[VirtualKey]) -> bool {
        methods
            .iter()
            .any(|m| m.is_virtual || keys.contains(&VirtualKey::from_decl(self, m)))
    }

    fn has_polymorphic_base(&self, bases: &[String]) -> bool {
        bases.iter().any(|base| {
            self.struct_layouts
                .get(base.as_str())
                .is_some_and(|l| l.has_vtable)
        })
    }

    fn has_user_ctor(methods: &[FunctionDecl], name: &str, short: &str) -> bool {
        methods
            .iter()
            .any(|m| (m.name == name || m.name == short) && (m.line != 0 || m.col != 0))
    }

    /// Transitive virtual bases of a new class: direct virtual bases plus
    /// the virtual bases of every direct base, in first-encountered order.
    fn collect_virtual_bases(&self, bases: &[String], flags: &[bool]) -> Vec<String> {
        let mut result: Vec<String> = Vec::new();
        for (i, base) in bases.iter().enumerate() {
            if flags.get(i).copied().unwrap_or(false) && !result.contains(base) {
                result.push(base.clone());
            }
            if let Some(layout) = self.struct_layouts.get(base) {
                for vb in &layout.virtual_bases {
                    if !result.contains(vb) {
                        result.push(vb.clone());
                    }
                }
            }
        }
        result
    }

    pub(in crate::sema) fn compute_struct_layout(
        &mut self,
        input: RecordLayout<'_>,
    ) -> Result<(), CompileError> {
        let mut acc = LayoutAccumulator::new();
        let bases: Vec<String> = input
            .base_classes
            .iter()
            .map(|b| self.canonical_class_name(b, Some(input.name)))
            .collect();
        if let Some(align) = input.alignment {
            acc.max_align = acc.max_align.max(align);
        }
        self.check_final_bases(&bases, input.line, input.col)?;
        let inherited_virtuals = self.collect_inherited_virtuals(&bases);
        self.validate_virtual_declarations(&input, &bases, &inherited_virtuals)?;
        let keys: Vec<VirtualKey> = inherited_virtuals.iter().map(|(_, k)| k.clone()).collect();
        let has_virtual_methods = self.has_virtual_own(input.methods, &keys);
        // Any polymorphic base contributes a vptr; it need not be the first
        // declared base (a non-polymorphic pad may come first).
        let primary_has_vtable = self.has_polymorphic_base(&bases);
        let has_vtable = has_virtual_methods || primary_has_vtable;
        let virtual_set = self.collect_virtual_bases(&bases, input.base_virtual);
        let (vbptr_offset, own_vptr_offset) = Self::reserve_header_ptrs(
            &mut acc,
            !virtual_set.is_empty(),
            has_virtual_methods && !primary_has_vtable,
        );
        self.layout_base_subobjects(&bases, input.base_virtual, &mut acc, input.line, input.col)?;

        self.layout_vtable_slots(input.methods, &bases, has_vtable, &mut acc.vtable_slots);

        self.layout_own_fields(
            input.fields,
            input.mutable_members,
            &mut acc,
            input.line,
            input.col,
        )?;

        acc.round_up();
        let nonvirtual_size = acc.offset;
        let virtual_base_offsets =
            self.layout_virtual_bases(&virtual_set, &mut acc, input.line, input.col)?;
        acc.round_up();
        let (vtables, dropped_vtables) =
            self.build_vtables(&crate::sema::classes::vtables::VTableBuildInput {
                class_name: input.name,
                base_classes: &bases,
                acc: &acc,
                has_vtable,
                virtual_set: &virtual_set,
                virtual_offsets: &virtual_base_offsets,
                own_vptr_offset,
            });
        let (size, align) = (acc.offset, acc.max_align);
        let layout = self.assemble_struct_layout(
            &input,
            LayoutAssembly {
                bases,
                virtual_bases: virtual_set,
                virtual_base_offsets,
                nonvirtual_size,
                vbptr_offset,
                has_vtable,
                acc,
                vtables,
                dropped_vtables,
            },
        );
        self.record_struct_layout(input.name, layout, size, align);
        Ok(())
    }

    fn reserve_header_ptrs(
        acc: &mut LayoutAccumulator,
        has_vbases: bool,
        needs_own_vptr: bool,
    ) -> (Option<usize>, usize) {
        let mut take_ptr = || {
            let off = acc.offset;
            acc.offset += 4;
            acc.max_align = acc.max_align.max(4);
            off
        };
        let vbptr_offset = has_vbases.then(&mut take_ptr);
        let own_vptr_offset = if needs_own_vptr { take_ptr() } else { 0 };
        (vbptr_offset, own_vptr_offset)
    }

    fn assemble_struct_layout(
        &self,
        input: &RecordLayout<'_>,
        data: LayoutAssembly,
    ) -> StructLayout {
        let pure_virtuals = self.collect_pure_virtuals(&data.bases, input.methods);
        let is_abstract = !pure_virtuals.is_empty();
        let short = QualifiedName::new(input.name).class_short_name();
        let has_user_declared_constructors = Self::has_user_ctor(input.methods, input.name, short);
        let final_methods = self.collect_final_methods(input.methods, &data.bases);
        StructLayout {
            is_class: input.is_class,
            is_final: input.is_final,
            has_user_declared_constructors,
            base_classes: data.bases,
            base_access: input.base_access.to_vec(),
            base_virtual: input.base_virtual.to_vec(),
            virtual_bases: data.virtual_bases,
            virtual_base_offsets: data.virtual_base_offsets,
            nonvirtual_size: data.nonvirtual_size,
            vbptr_offset: data.vbptr_offset,
            base_offsets: data.acc.base_offsets,
            direct_base_offsets: data.acc.direct_base_offsets,
            fields: data.acc.struct_fields,
            size: data.acc.offset,
            align: data.acc.max_align,
            has_vtable: data.has_vtable,
            vtable_slots: data.acc.vtable_slots,
            vtables: data.vtables,
            dropped_vtables: data.dropped_vtables,
            private_members: input.private_members.iter().cloned().collect(),
            protected_members: input.protected_members.iter().cloned().collect(),
            is_abstract,
            pure_virtuals,
            final_methods,
        }
    }

    fn layout_virtual_bases(
        &self,
        virtual_set: &[String],
        acc: &mut LayoutAccumulator,
        line: usize,
        col: usize,
    ) -> Result<Vec<(String, usize)>, CompileError> {
        let mut virtual_base_offsets = Vec::new();
        for vb in virtual_set {
            let Some(vbl) = self.struct_layouts.get(vb) else {
                continue;
            };
            let align = vbl.align.max(1);
            if !acc.offset.is_multiple_of(align) {
                acc.offset += align - (acc.offset % align);
            }
            let voff = acc.offset;
            acc.offset = acc
                .offset
                .checked_add(vbl.nonvirtual_size)
                .ok_or_else(|| CompileError::new("object layout is too large", line, col))?;
            acc.max_align = acc.max_align.max(vbl.align);
            virtual_base_offsets.push((vb.clone(), voff));
            acc.base_offsets.push((vb.clone(), voff));
            for (sub_b, sub_off) in &vbl.base_offsets {
                if !vbl.virtual_bases.contains(sub_b) {
                    acc.base_offsets.push((sub_b.clone(), voff + sub_off));
                }
            }
            for entry in &mut acc.direct_base_offsets {
                if entry.0 == *vb && entry.1 == usize::MAX {
                    entry.1 = voff;
                }
            }
        }
        for entry in &mut acc.direct_base_offsets {
            if entry.1 == usize::MAX {
                entry.1 = 0;
            }
        }
        Ok(virtual_base_offsets)
    }

    /// Resolves a record's `alignas(...)` attribute in the record's own scope.
    pub(in crate::sema) fn resolve_record_alignment(
        &mut self,
        alignment: &mut Option<Type>,
        class_name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<usize>, CompileError> {
        let Some(align_ty) = alignment.as_mut() else {
            return Ok(None);
        };
        self.with_current_class(class_name, |sema| {
            sema.resolve_and_instantiate_type(align_ty, line, col)?;
            sema.complete_object_type(align_ty, line, col)
        })?;
        Ok(Some(align_ty.align_of(&self.struct_aligns)))
    }

    /// Validates `override`/`final` against the semantic signatures of base
    /// virtuals, including return and exception-specification compatibility.
    fn validate_virtual_declarations(
        &self,
        input: &RecordLayout<'_>,
        bases: &[String],
        inherited: &[(String, VirtualKey)],
    ) -> Result<(), CompileError> {
        let inherited_finals: Vec<VirtualKey> = bases
            .iter()
            .filter_map(|base| self.struct_layouts.get(base.as_str()))
            .flat_map(|layout| layout.final_methods.iter().cloned())
            .collect();
        for m in input.methods.iter() {
            let err = |msg: String| Err(CompileError::new(msg, m.line, m.col));
            if m.is_static && (m.qualifiers.is_override || m.qualifiers.is_final) {
                return err(format!(
                    "static member function '{}::{}' cannot be override or final",
                    input.name, m.name
                ));
            }
            let key = VirtualKey::from_decl(self, m);
            let base = inherited.iter().find(|(_, k)| *k == key);
            // libc++'s ctype<char> specialization has no do_is virtuals.
            let ctype_char_do_is = m.qualifiers.is_override
                && m.name == "do_is"
                && m.params.len() == 2
                && base.is_some_and(|(base_name, _)| {
                    let compact: String =
                        base_name.chars().filter(|c| !c.is_whitespace()).collect();
                    compact == "ctype<char>" || compact.ends_with("::ctype<char>")
                });
            if ctype_char_do_is || (base.is_none() && m.qualifiers.is_override) {
                return err(format!(
                    "'{}::{}' marked override but overrides no virtual method",
                    input.name, m.name
                ));
            }
            if base.is_some() {
                if m.is_static {
                    return err(format!(
                        "static member function '{}::{}' cannot override a virtual function",
                        input.name, m.name
                    ));
                }
                if inherited_finals.contains(&key) {
                    return err(format!(
                        "'{}::{}' overrides a final method",
                        input.name, m.name
                    ));
                }
            } else if m.qualifiers.is_final && !m.is_virtual {
                return err("only virtual member functions can be marked final".to_string());
            }
        }
        Ok(())
    }

    /// Lays out this record's own fields after all base subobjects.
    fn layout_own_fields(
        &mut self,
        fields: &[StructFieldDecl],
        mutable_members: &[String],
        acc: &mut LayoutAccumulator,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        for (fname, ftype, finit) in fields {
            let fsize = ftype.checked_size_of(&self.struct_sizes).ok_or_else(|| {
                let name = ftype
                    .base_record_name()
                    .map_or_else(|| ftype.to_c_type(), str::to_owned);
                CompileError::incomplete_type(
                    name,
                    format!(
                        "field '{}' has incomplete type '{}'",
                        fname,
                        ftype.to_c_type()
                    ),
                    line,
                    col,
                )
            })?;
            let falign = ftype.align_of(&self.struct_aligns);
            acc.max_align = acc.max_align.max(falign);

            if falign > 0 && !acc.offset.is_multiple_of(falign) {
                acc.offset += falign - (acc.offset % falign);
            }

            acc.struct_fields.push(StructField {
                name: fname.clone(),
                ty: ftype.clone(),
                offset: acc.offset,
                default_init: finit.as_ref().map(|(e, _, _)| e.clone()),
                is_mutable: mutable_members.contains(fname),
            });

            acc.offset += fsize;
        }
        Ok(())
    }

    /// Lays out all base subobjects sequentially in declaration order.
    fn layout_base_subobjects(
        &mut self,
        base_classes: &[String],
        base_virtual: &[bool],
        acc: &mut LayoutAccumulator,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        for (idx, base_name) in base_classes.iter().enumerate() {
            let Some(base_layout) = self.struct_layouts.get(base_name).cloned() else {
                continue;
            };
            if base_virtual.get(idx).copied().unwrap_or(false) {
                // Placed once, after the non-virtual part; the placeholder
                // offset is patched there (usize::MAX marks it). Its
                // vtable slots still seed this class's primary table.
                if base_layout.has_vtable && acc.vtable_slots.is_empty() {
                    acc.vtable_slots = base_layout.vtable_slots.clone();
                }
                acc.direct_base_offsets
                    .push((base_name.clone(), usize::MAX));
                continue;
            }
            let base_offset = if acc.offset == 0
                && base_layout.fields.is_empty()
                && !base_layout.has_vtable
            {
                0
            } else {
                let align = base_layout.align.max(1);
                if !acc.offset.is_multiple_of(align) {
                    acc.offset += align - (acc.offset % align);
                }
                let base_offset = acc.offset;
                acc.offset = acc
                    .offset
                    .checked_add(base_layout.nonvirtual_size)
                    .ok_or_else(|| CompileError::new("object layout is too large", line, col))?;
                base_offset
            };
            acc.max_align = acc.max_align.max(base_layout.align);
            acc.direct_base_offsets
                .push((base_name.clone(), base_offset));
            acc.base_offsets.push((base_name.clone(), base_offset));
            for (sub_b, sub_off) in &base_layout.base_offsets {
                // Virtual subobjects of the base are shared at this
                // class's own virtual placement, not copied here.
                if base_layout.virtual_bases.contains(sub_b) {
                    continue;
                }
                acc.base_offsets
                    .push((sub_b.clone(), base_offset + sub_off));
            }
            if base_layout.has_vtable && acc.vtable_slots.is_empty() {
                acc.vtable_slots = base_layout.vtable_slots.clone();
            }
            for mut bf in base_layout.fields {
                bf.offset = base_offset
                    .checked_add(bf.offset)
                    .ok_or_else(|| CompileError::new("object layout is too large", line, col))?;
                acc.struct_fields.push(bf);
            }
        }
        Ok(())
    }
    /// Builds one vtable descriptor per polymorphic subobject.
    ///
    /// A derived class has no own vptr of its own; it reuses the vptr of the
    /// first polymorphic base, wherever that subobject actually sits. A class
    /// only owns a vptr at offset zero when it declares virtuals and no base
    /// is polymorphic.
    fn collect_pure_virtuals(
        &self,
        base_classes: &[String],
        methods: &[FunctionDecl],
    ) -> crate::collections::HashSet<String> {
        let mut pure_virtuals = crate::collections::HashSet::default();
        for base_name in base_classes {
            if let Some(base_layout) = self.struct_layouts.get(base_name) {
                for pv in &base_layout.pure_virtuals {
                    pure_virtuals.insert(pv.clone());
                }
            }
        }
        for m in methods {
            if m.is_pure_virtual {
                pure_virtuals.insert(m.name.clone());
            } else {
                pure_virtuals.remove(&m.name);
            }
        }
        pure_virtuals
    }

    fn record_struct_layout(
        &mut self,
        name: &str,
        layout: StructLayout,
        offset: usize,
        max_align: usize,
    ) {
        if !self.struct_order.contains(&name.to_string()) {
            self.struct_order.push(name.to_string());
        }
        self.struct_sizes.insert(name.to_string(), offset);
        self.struct_aligns.insert(name.to_string(), max_align);
        self.struct_layouts.insert(name.to_string(), layout.clone());
        if let Some(alias) = QualifiedName::new(name).implicit_alias() {
            let alias_s = alias.to_string();
            // A real declaration with the same unqualified name is a different
            // type; do not let the implicit std alias overwrite it.
            if !self.struct_order.contains(&alias_s) {
                self.struct_sizes.insert(alias_s.clone(), offset);
                self.struct_aligns.insert(alias_s.clone(), max_align);
                self.struct_layouts.insert(alias_s, layout);
            }
        }
    }

    pub fn mangle_func_decl(&self, f: &FunctionDecl) -> String {
        self.mangle_decl_name(&f.name, &f.params, f.qualifiers.is_variadic)
    }

    pub(crate) fn method_parameters(class: &str, method: &FunctionDecl) -> Vec<Param> {
        let mut params = method.params.clone();
        if !method.is_static {
            params.insert(
                0,
                crate::sema::declarations::program::this_param(class, method.is_const),
            );
        }
        params
    }

    pub(crate) fn mangle_method(
        &self,
        name: &str,
        params: &[Param],
        ref_qualifier: RefQualifier,
        is_variadic: bool,
    ) -> String {
        let mut mangled = self.mangle_decl_name(name, params, is_variadic);
        match ref_qualifier {
            RefQualifier::LValue => mangled.push_str("_R"),
            RefQualifier::RValue => mangled.push_str("_O"),
            RefQualifier::None => {}
        }
        mangled
    }

    pub fn mangle_decl_name(&self, name: &str, params: &[Param], is_variadic: bool) -> String {
        if name == "main"
            || crate::name::is_printf(name)
            || name == "malloc"
            || name == "free"
            || name == "exit"
            || name == "__builtin_wasm_memory_size"
            || name == "print_char"
            || name == "print_int"
            || name == "print_double"
            || name == "read_char"
        {
            return name.to_string();
        }
        let mut s = format!("{}_", name);
        for p in params {
            match &p.ty {
                Type::Int => s.push('i'),
                Type::UnsignedInt => s.push('j'),
                Type::Long => s.push('l'),
                Type::UnsignedLong => s.push('m'),
                Type::LongLong => s.push('x'),
                Type::UnsignedLongLong => s.push('y'),
                Type::Short => s.push('s'),
                Type::UnsignedShort => s.push('t'),
                Type::Char => s.push('c'),
                Type::SignedChar => s.push('a'),
                Type::UnsignedChar => s.push('h'),
                Type::Bool => s.push('b'),
                Type::Float => s.push('f'),
                Type::Double => s.push('d'),
                Type::LongDouble => s.push('e'),
                Type::Void => s.push('v'),
                Type::Nullptr => s.push_str("Dn"),
                Type::Pointer(inner) => s.push_str(&format!("P{:?}", inner)),
                Type::Reference(inner) => s.push_str(&format!("R{:?}", inner)),
                Type::RvalueReference(inner) => s.push_str(&format!("RR{:?}", inner)),
                Type::Struct(name) => s.push_str(&format!("S{}", name)),
                Type::Enum(e) => s.push_str(&format!("E{}", e.name)),
                Type::Array(elem, n) => s.push_str(&format!("A{}_{:?}", n, elem)),
                Type::Const(inner) => s.push_str(&format!("K{:?}", inner)),
                _ => s.push('u'),
            }
        }
        if is_variadic {
            s.push('z');
        }
        s
    }
}

impl Sema {
    /// Evaluates `__is_empty(T)` according to C++17 `[meta.unary.prop]`.
    pub(crate) fn is_empty_type(
        &self,
        ty: &Type,
        pos: (usize, usize),
    ) -> Result<bool, CompileError> {
        let Type::Struct(name) = ty.strip_const() else {
            return Ok(false);
        };
        let plain = QualifiedName::new(name).plain();
        if self.incomplete_structs.contains(name) || self.incomplete_structs.contains(plain) {
            return Err(CompileError::incomplete_type(
                name.as_str(),
                format!("invalid application of '__is_empty' to an incomplete type '{name}'"),
                pos.0,
                pos.1,
            ));
        }
        let Some(layout) = self
            .struct_layouts
            .get(name)
            .or_else(|| self.struct_layouts.get(&*plain))
        else {
            return Err(CompileError::incomplete_type(
                name.as_str(),
                format!("invalid application of '__is_empty' to an incomplete type '{name}'"),
                pos.0,
                pos.1,
            ));
        };
        Ok(layout.fields.is_empty() && !layout.has_vtable)
    }
}
