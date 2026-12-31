//! Constructor and destructor lowering for functions.

use crate::codegen::*;
use crate::sema::StructLayout;

struct BaseCopyTarget<'a> {
    name: &'a str,
    layout: &'a StructLayout,
    offset: u32,
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn is_constructor_name(func_name: &str, cls: &str) -> bool {
        let short_cls = QualifiedName::new(cls).class_short_name();
        let short_base = short_cls.split('<').next().unwrap_or(short_cls);
        let func_base = func_name.split('<').next().unwrap_or(func_name);
        func_name == cls
            || func_name == short_cls
            || (!short_base.is_empty() && func_base == short_base)
    }

    pub(in crate::codegen) fn compile_constructor_prologue(
        &mut self,
        f: &FunctionDecl,
        cls: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let short_cls = QualifiedName::new(cls).class_short_name();
        if Self::is_constructor_name(&f.name, cls) {
            self.compile_constructor_body(f, cls, ctx, code)?;
        } else if f.name == format!("~{}", cls) || f.name == format!("~{}", short_cls) {
            // Destructor: reinstall this class's vtable in case derived overwrote it
            self.install_class_vtable(cls, ctx.init_vbases, code);
        }
        Ok(())
    }

    /// Emits the body of a constructor: base constructor calls, the class
    /// vtable, and the member initializers.
    pub(in crate::codegen) fn compile_constructor_body(
        &mut self,
        f: &FunctionDecl,
        cls: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let short_cls = QualifiedName::new(cls).class_short_name();
        if let Some((_, target_args, is_brace)) = f
            .ctor_initializers
            .iter()
            .find(|(name, _, _)| name == cls || name == short_cls)
        {
            // A brace delegating init prefers an initializer_list ctor.
            if *is_brace && self.try_compile_ilist_field_init(cls, 0, target_args, ctx, code)? {
                return Ok(());
            }
            let arg_types: Vec<Type> = target_args
                .iter()
                .map(|a| self.get_expr_type(a, ctx))
                .collect();
            let Some((ctor_idx, sig)) =
                self.find_constructor_sig_with_args(cls, &arg_types, Some(target_args))
            else {
                return Err(CompileError::new(
                    format!("no matching target constructor found in class '{cls}'"),
                    f.line,
                    f.col,
                ));
            };
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), target_args, ctx, code)?;
            return Ok(());
        }

        // Install vbptrs before base constructors run: a base ctor body
        // that uses a virtual-base member (e.g. basic_istream::init)
        // adjusts through the vbptr and needs the complete-object deltas.
        if ctx.init_vbases {
            self.emit_vbptr_stores(cls, true, code, |code| {
                code.push(OP_LOCAL_GET);
                write_u32(code, 0); // this
            });
        }
        self.compile_base_constructor_calls(f, cls, ctx, code)?;
        self.install_class_vtable(cls, ctx.init_vbases, code);
        let Some(layout) = self.sema.struct_layouts.get(cls) else {
            return Ok(());
        };
        self.compile_member_initializers(f, layout, ctx, code)
    }

    /// Returns `(vptr_offset, vtable_address)` for every polymorphic
    /// subobject of `cls`.
    pub(in crate::codegen) fn vtable_installs(&self, cls: &str) -> Vec<(u32, u32)> {
        self.vtable_offsets
            .get(cls)
            .or_else(|| {
                self.vtable_offsets
                    .get(QualifiedName::new(cls).alternate().as_ref())
            })
            .cloned()
            .unwrap_or_default()
    }
    /// Installs all of the class's vtable pointers in the object under
    /// construction. `this` is local 0, as in every constructor body.
    pub(in crate::codegen) fn install_class_vtable(
        &mut self,
        cls: &str,
        init_vbases: bool,
        code: &mut Vec<u8>,
    ) {
        let installs = self.vtable_installs(cls);
        // A base-object ctor/dtor must not point the virtual base
        // subobjects at this class's tables: they do not sit where this
        // class's layout puts them inside the most-derived object.
        let installs: Vec<(u32, u32)> = if init_vbases {
            installs
        } else if let Some(layout) = self.sema.struct_layouts.get(cls) {
            let skip: Vec<u32> = layout
                .vtables
                .iter()
                .filter(|t| layout.virtual_bases.contains(&t.owner))
                .map(|t| t.vptr_offset as u32)
                .collect();
            installs
                .into_iter()
                .filter(|(off, _)| !skip.contains(off))
                .collect()
        } else {
            installs
        };
        self.emit_vtable_stores(&installs, code, |code| {
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
        });
        // Base-object variants never install vbptrs: the most-derived
        // constructor already stored the complete-object deltas before
        // calling them, and storing this class's own (most-derived-shaped)
        // block would corrupt adjustments for the rest of construction.
        if init_vbases {
            self.emit_vbptr_stores(cls, true, code, |code| {
                code.push(OP_LOCAL_GET);
                write_u32(code, 0); // this
            });
        }
    }

    /// Stores the vbptr of every subobject of `cls` that carries one.
    /// In a base-object variant, subobjects that are themselves virtual
    /// bases are skipped: their vbptrs are installed by the most-derived
    /// constructor at the complete-object offsets.
    pub(in crate::codegen) fn emit_vbptr_stores(
        &self,
        cls: &str,
        init_vbases: bool,
        code: &mut Vec<u8>,
        mut emit_address: impl FnMut(&mut Vec<u8>),
    ) {
        let Some(installs) = self.vbptr_offsets.get(cls) else {
            return;
        };
        let skip: Vec<String> = if init_vbases {
            Vec::new()
        } else {
            self.sema
                .struct_layouts
                .get(cls)
                .map(|l| l.virtual_bases.clone())
                .unwrap_or_default()
        };
        for (off, addr, owner) in installs {
            if skip.contains(owner) {
                continue;
            }
            emit_address(code);
            code.push(OP_I32_CONST);
            write_i32(code, *addr as i32);
            self.emit_store(&Type::Int, *off, code);
        }
    }

    pub(in crate::codegen) fn emit_vtable_stores(
        &self,
        tables: &[(u32, u32)],
        code: &mut Vec<u8>,
        mut emit_address: impl FnMut(&mut Vec<u8>),
    ) {
        for &(offset, vtable) in tables {
            emit_address(code);
            code.push(OP_I32_CONST);
            write_i32(code, vtable as i32);
            self.emit_store(&Type::Int, offset, code);
        }
    }

    /// Calls the constructor of every base subobject.
    pub(in crate::codegen) fn compile_base_constructor_calls(
        &mut self,
        f: &FunctionDecl,
        cls: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Some(layout) = self.sema.struct_layouts.get(cls).cloned() else {
            return Ok(());
        };
        // Virtual bases are initialized once, by the most-derived
        // constructor, before the direct bases ([class.base.init]/3).
        if ctx.init_vbases {
            for (vb, voff) in &layout.virtual_base_offsets {
                self.compile_one_base_ctor(f, cls, vb, *voff, false, ctx, code)?;
            }
        }
        for (idx, (base_name, base_offset)) in layout.direct_base_offsets.iter().enumerate() {
            if layout.base_virtual.get(idx).copied().unwrap_or(false) {
                continue;
            }
            self.compile_one_base_ctor(f, cls, base_name, *base_offset, true, ctx, code)?;
        }
        Ok(())
    }

    /// The base-object variant of a class destructor, when one was emitted.
    fn baseobj_dtor_idx(&self, base_name: &str) -> Option<u32> {
        let short = QualifiedName::new(base_name).class_short_name();
        if let Some(&idx) = self
            .func_indices
            .get(&format!("{}_~{}__baseobj", base_name, short))
        {
            return Some(idx);
        }
        let (_, sig) = self.find_destructor_sig(base_name, "~")?;
        self.func_indices
            .get(&format!("{}__baseobj", sig.mangled_name))
            .copied()
    }

    #[allow(clippy::too_many_arguments)]
    fn compile_one_base_ctor(
        &mut self,
        f: &FunctionDecl,
        cls: &str,
        base_name: &str,
        base_offset: usize,
        baseobj: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let (base_args, base_is_brace) = f
            .ctor_initializers
            .iter()
            .find(|(name, _, _)| {
                crate::sema::Sema::mem_initializer_base(
                    name,
                    &self.sema.canonical_class_name(name, Some(cls)),
                    base_name,
                )
            })
            .map_or((&[][..], false), |(_, args, brace)| {
                (args.as_slice(), *brace)
            });
        let arg_types: Vec<Type> = base_args
            .iter()
            .map(|a| self.get_expr_type(a, ctx))
            .collect();
        // A brace mem-init preferentially selects an initializer_list
        // constructor when every element converts to its element type.
        let brace_ilist_viable = base_is_brace
            && !baseobj
            && !base_args.is_empty()
            && self
                .sema
                .initializer_list_param_type(base_name)
                .is_some_and(|list_ty| {
                    self.sema
                        .extract_initializer_list_element_type(&list_ty)
                        .is_some_and(|elem| {
                            arg_types
                                .iter()
                                .zip(base_args.iter())
                                .all(|(ty, a)| self.sema.can_copy_init_assign(&elem, ty, Some(a)))
                        })
                });
        if brace_ilist_viable
            && self.try_compile_ilist_field_init(base_name, base_offset, base_args, ctx, code)?
        {
            if let Some(d_idx) = self.lookup_struct_dtor(base_name) {
                let c_idx = ctx.register_cleanup(d_idx, base_offset as u32, true)?;
                self.emit_mark_cleanup_active(c_idx, ctx, code);
            }
            return Ok(());
        }
        if let Some((b_idx, sig)) =
            self.find_constructor_sig_with_args(base_name, &arg_types, Some(base_args))
        {
            let call_idx = if baseobj {
                self.func_indices
                    .get(&format!("{}__baseobj", sig.mangled_name))
                    .copied()
                    .unwrap_or(b_idx)
            } else {
                b_idx
            };
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            if base_offset != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, base_offset as i32);
                code.push(OP_I32_ADD);
            }
            self.emit_ctor_call_with_caller_cleanup((call_idx, &sig), base_args, ctx, code)?;
            if let Some(d_idx) = self.lookup_struct_dtor(base_name) {
                let d_idx = if baseobj {
                    self.baseobj_dtor_idx(base_name).unwrap_or(d_idx)
                } else {
                    d_idx
                };
                let c_idx = ctx.register_cleanup(d_idx, base_offset as u32, true)?;
                self.emit_mark_cleanup_active(c_idx, ctx, code);
            }
            return Ok(());
        }
        // A paren mem-init of an aggregate base with arguments matches no
        // constructor; only a brace mem-init (or a whole-object copy) may
        // fall through to field-by-field aggregate initialization.
        let whole_object = base_args.len() == 1
            && matches!(
                self.get_expr_type(&base_args[0], ctx)
                    .strip_reference()
                    .strip_const(),
                Type::Struct(_)
            );
        if !base_is_brace && !base_args.is_empty() && !whole_object {
            return Err(CompileError::new(
                format!("no matching constructor for initialization of base '{base_name}'"),
                f.line,
                f.col,
            ));
        }
        if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned() {
            self.compile_base_aggregate_fallback(
                BaseCopyTarget {
                    name: base_name,
                    layout: &base_layout,
                    offset: base_offset as u32,
                },
                base_args,
                ctx,
                code,
            )?;
        }
        Ok(())
    }

    fn compile_base_aggregate_fallback(
        &mut self,
        target: BaseCopyTarget<'_>,
        base_args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let whole_object = base_args.len() == 1
            && matches!(
                self.get_expr_type(&base_args[0], ctx)
                    .strip_reference()
                    .strip_const(),
                Type::Struct(_)
            );
        if whole_object {
            self.emit_base_subobject_copy(target, &base_args[0], ctx, code)
        } else {
            self.emit_field_initializers(target.layout, base_args, target.offset, ctx, code)
        }
    }

    /// Copies a whole base subobject from a synthesized copy/move constructor
    /// argument. The argument is an object, not a field value, so it must be
    /// copied bytewise; treating it as a field value would store the object's
    /// address with the field's width (e.g. `i64.store` of an `i32`).
    fn emit_base_subobject_copy(
        &mut self,
        target: BaseCopyTarget<'_>,
        src: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let base_name = target.name;
        let base_layout = target.layout;
        let base_offset = target.offset;
        // Destination: this + base_offset, held in scratch2.
        code.push(OP_LOCAL_GET);
        write_u32(code, 0);
        if base_offset != 0 {
            code.push(OP_I32_CONST);
            write_i32(code, base_offset as i32);
            code.push(OP_I32_ADD);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);

        // Source: the argument may already point at the base subobject (move
        // constructors cast to Base&&), or at the complete derived object.
        self.compile_expr(src, ctx, code)?;
        let src_is_base = matches!(
            self.get_expr_type(src, ctx).strip_reference().strip_const(),
            Type::Struct(name) if name == base_name
        );
        if !src_is_base && base_offset != 0 {
            code.push(OP_I32_CONST);
            write_i32(code, base_offset as i32);
            code.push(OP_I32_ADD);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);

        for i in 0..base_layout.size {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch2);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_LOAD8_U);
            write_u32(code, 0);
            write_u32(code, i as u32);
            code.push(OP_I32_STORE8);
            write_u32(code, 0);
            write_u32(code, i as u32);
        }
        Ok(())
    }

    pub(in crate::codegen) fn emit_field_initializers(
        &mut self,
        layout: &StructLayout,
        args: &[Expr],
        base_offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        for (j, a) in args.iter().enumerate() {
            if let Some(sub_fld) = layout.fields.get(j) {
                code.push(OP_LOCAL_GET);
                write_u32(code, 0); // this
                self.compile_field_init_value(&sub_fld.ty, a, ctx, code)?;
                self.emit_store(&sub_fld.ty, base_offset + sub_fld.offset as u32, code);
            }
        }
        Ok(())
    }

    /// A reference member binds to the object named by its initializer
    /// ([dcl.init.ref]); a prvalue initializer is materialized and the
    /// temporary's lifetime is extended to the enclosing scope
    /// ([class.temporary]/6).
    pub(in crate::codegen) fn compile_field_init_value(
        &mut self,
        fld_ty: &Type,
        arg: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if fld_ty.is_reference() {
            let temps_before = ctx.temp_objects.len();
            self.compile_lvalue_addr(arg, ctx, code)?;
            let new_temps: Vec<_> = ctx.temp_objects.drain(temps_before..).collect();
            if let Some(scope) = ctx.scope_objects.last_mut() {
                for (sname, slot, _needs_dtor, clean_idx) in new_temps {
                    scope.push((format!("{sname}$ref_temp"), fld_ty.clone(), slot, clean_idx));
                }
            }
            return Ok(());
        }
        self.compile_converted_value(arg, fld_ty, ctx, code)?;
        Ok(())
    }

    fn base_field_count(&self, layout: &StructLayout) -> usize {
        // Virtual-base fields are not flattened into the derived layout
        // (they live in the separate virtual-base subobject), so they must
        // not count toward the fields own initializers skip over.
        layout
            .base_classes
            .iter()
            .zip(&layout.base_virtual)
            .filter(|(_, is_virtual)| !**is_virtual)
            .filter_map(|(b, _)| self.sema.struct_layouts.get(b))
            .map(|bl| bl.fields.len())
            .sum()
    }

    /// Emits the member initializers in declaration order. Base subobjects
    /// are initialized by their own constructors.
    pub(in crate::codegen) fn compile_member_initializers(
        &mut self,
        f: &FunctionDecl,
        layout: &StructLayout,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let base_field_count = self.base_field_count(layout);
        for fld in layout.fields.iter().skip(base_field_count) {
            let user_init = f
                .ctor_initializers
                .iter()
                .find(|(name, _, _)| name == &fld.name)
                .map(|(_, args, brace)| (args.as_slice(), *brace));
            // NSDMI arrives already wrapped as a single init-list expression,
            // so its brace shape is encoded in the expression itself.
            let (init_args, init_is_brace) = match user_init {
                Some((args, brace)) => (Some(args), brace),
                None => (fld.default_init.as_ref().map(std::slice::from_ref), true),
            };
            if let Type::Struct(sname) = fld.ty.strip_const() {
                self.compile_struct_field_init(
                    sname,
                    fld.offset,
                    init_args,
                    init_is_brace,
                    ctx,
                    code,
                )?;
                if let Some(d_idx) = self.lookup_struct_dtor(sname) {
                    let c_idx = ctx.register_cleanup(d_idx, fld.offset as u32, true)?;
                    self.emit_mark_cleanup_active(c_idx, ctx, code);
                }
            } else if let Type::Array(elem_ty, count) = fld.ty.strip_const()
                && let Type::Struct(sname) = elem_ty.strip_const()
                && init_args.is_none_or(|a| a.is_empty())
                && let Some((ctor_idx, sig)) = self.find_constructor_sig(sname, &[])
            {
                let elem_size = u32::try_from(elem_ty.size_of(&self.sema.struct_sizes))
                    .map_err(|_| crate::internal_error!(f.line, f.col, "member is too large"))?;
                for i in 0..*count {
                    let member_offset = (fld.offset as u32)
                        .checked_add((i as u32).checked_mul(elem_size).ok_or_else(|| {
                            crate::internal_error!(f.line, f.col, "member is too large")
                        })?)
                        .ok_or_else(|| {
                            crate::internal_error!(f.line, f.col, "member is too large")
                        })?;
                    code.push(OP_LOCAL_GET);
                    write_u32(code, 0); // this
                    code.push(OP_I32_CONST);
                    write_i32(code, member_offset as i32);
                    code.push(OP_I32_ADD);
                    self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), &[], ctx, code)?;
                    if let Some(d_idx) = self.lookup_struct_dtor(sname) {
                        let c_idx = ctx.register_cleanup(d_idx, member_offset, true)?;
                        self.emit_mark_cleanup_active(c_idx, ctx, code);
                    }
                }
            } else if let Some(args) = init_args {
                self.compile_member_init_expr(fld, args, ctx, code)?;
            }
        }
        Ok(())
    }

    pub(in crate::codegen) fn emit_member_destructors(
        &mut self,
        func_name: &str,
        cls: &str,
        line: usize,
        col: usize,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let short_cls = QualifiedName::new(cls).class_short_name();
        if func_name != format!("~{}", cls) && func_name != format!("~{}", short_cls) {
            return Ok(());
        }
        let Some(layout) = self.sema.struct_layouts.get(cls) else {
            return Ok(());
        };
        let base_field_count = self.base_field_count(layout);
        for fld in layout.fields.iter().skip(base_field_count).rev() {
            if let Type::Struct(sname) = fld.ty.strip_const() {
                if let Some(d_idx) = self.lookup_struct_dtor(sname) {
                    code.push(OP_LOCAL_GET);
                    write_u32(code, 0); // this
                    code.push(OP_I32_CONST);
                    write_i32(code, fld.offset as i32);
                    code.push(OP_I32_ADD);
                    code.push(OP_CALL);
                    write_u32(code, d_idx);
                }
            } else if let Type::Array(elem_ty, count) = fld.ty.strip_const()
                && let Type::Struct(sname) = elem_ty.strip_const()
            {
                let Some(d_idx) = self.lookup_struct_dtor(sname) else {
                    continue;
                };
                let elem_size = u32::try_from(elem_ty.size_of(&self.sema.struct_sizes))
                    .map_err(|_| crate::internal_error!(line, col, "member is too large"))?;
                for i in (0..*count).rev() {
                    let member_offset = (fld.offset as u32)
                        .checked_add((i as u32).checked_mul(elem_size).ok_or_else(|| {
                            crate::internal_error!(line, col, "member is too large")
                        })?)
                        .ok_or_else(|| crate::internal_error!(line, col, "member is too large"))?;
                    code.push(OP_LOCAL_GET);
                    write_u32(code, 0); // this
                    code.push(OP_I32_CONST);
                    write_i32(code, member_offset as i32);
                    code.push(OP_I32_ADD);
                    code.push(OP_CALL);
                    write_u32(code, d_idx);
                }
            }
        }
        Ok(())
    }

    pub(in crate::codegen) fn emit_base_destructors(
        &self,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if !ctx.is_dtor {
            return;
        }
        let Some(cls) = ctx.current_class.as_deref() else {
            return;
        };
        let Some(layout) = self.sema.struct_layouts.get(cls) else {
            return;
        };
        for (idx, (base_name, base_offset)) in layout.direct_base_offsets.iter().enumerate().rev() {
            if layout.base_virtual.get(idx).copied().unwrap_or(false) {
                continue;
            }
            self.emit_one_base_dtor(base_name, *base_offset, true, code);
        }
        // Virtual bases are destroyed last, once, by the most-derived
        // destructor ([class.destroy] reverse construction order).
        if ctx.init_vbases {
            for (vb, voff) in layout.virtual_base_offsets.iter().rev() {
                self.emit_one_base_dtor(vb, *voff, false, code);
            }
        }
    }

    fn emit_one_base_dtor(
        &self,
        base_name: &str,
        base_offset: usize,
        baseobj: bool,
        code: &mut Vec<u8>,
    ) {
        if let Some(b_idx) = self.lookup_struct_dtor(base_name) {
            let b_idx = if baseobj {
                self.baseobj_dtor_idx(base_name).unwrap_or(b_idx)
            } else {
                b_idx
            };
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            if base_offset != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, base_offset as i32);
                code.push(OP_I32_ADD);
            }
            code.push(OP_CALL);
            write_u32(code, b_idx);
        }
    }

    /// Whether the sole argument is already a value of the list type
    /// (`v(il)`), so wrapping it would make the list itself one element.
    /// Element types must match so a genuine single element of list type
    /// for a nested list still wraps.
    pub(in crate::codegen) fn is_already_typed_list(
        &self,
        args: &[Expr],
        list_ty: &Type,
        ctx: &FunctionContext,
    ) -> bool {
        let [only] = args else { return false };
        if matches!(
            only,
            Expr::TypedInitList { .. } | Expr::InitializerList { .. }
        ) {
            return false;
        }
        let arg_ty = self.get_expr_type(only, ctx);
        let (Some(want), Some(got)) = (
            self.sema.extract_initializer_list_element_type(list_ty),
            self.sema.extract_initializer_list_element_type(&arg_ty),
        ) else {
            return false;
        };
        want == got || want.to_c_type() == got.to_c_type()
    }
}
