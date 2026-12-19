//! Initialization of the namespace-scope objects.
//!
//! They are dynamically initialized before `main`'s body; their destructors
//! are queued and run in reverse order.

use super::GlobalInit;
use crate::codegen::statements::local_initializers::InitCursor;
use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Emits the dynamic initializers of the namespace-scope objects.
    pub(in crate::codegen) fn compile_global_initializers(
        &mut self,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.current_scratch1.set(ctx.scratch1);
        self.current_scratch_i64.set(ctx.scratch_i64);
        let inits = self.global_inits.clone();
        for (gname, gty, init_opt) in inits {
            let Some(&goffset) = self.global_offsets.get(&gname) else {
                continue;
            };
            let global = GlobalInit {
                ty: &gty,
                init: &init_opt,
                offset: goffset,
            };
            if gty.is_reference() {
                // A reference with static storage binds its referent once.
                if let Some(init_expr) = &init_opt {
                    let referent = gty.deref_type().cloned().unwrap_or_else(|| gty.clone());
                    self.compile_static_reference_binding(
                        goffset, &referent, init_expr, ctx, code,
                    )?;
                }
            } else if self.sema.is_initializer_list_type(&gty) {
                self.compile_global_initializer_list(&global, ctx, code)?;
            } else if let Type::Struct(sname) = gty.strip_const() {
                self.compile_global_struct_init(&global, sname, ctx, code)?;
            } else if let Type::Array(elem_ty, _) = gty.strip_const() {
                self.compile_global_array_init(&global, elem_ty, ctx, code)?;
            } else if let Some(init_expr) = &init_opt {
                if gname.contains("::")
                    && gty.is_const()
                    && (gty.strip_const().is_integer() || matches!(gty.strip_const(), Type::Bool))
                    && let Some(&value) = self.sema.static_const_values.get(&gname)
                {
                    let folded = Expr::IntLiteral(value, gty.strip_const().clone());
                    self.compile_global_scalar_init(&global, &folded, ctx, code)?;
                } else {
                    self.compile_global_scalar_init(&global, init_expr, ctx, code)?;
                }
            }
        }
        Ok(())
    }

    /// Emits the initializer of one namespace-scope object.
    pub(in crate::codegen) fn compile_global_scalar_init(
        &mut self,
        global: &GlobalInit<'_>,
        init_expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        code.push(OP_I32_CONST);
        write_i32(code, global.offset as i32);
        match init_expr {
            Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                if elements.is_empty() {
                    self.emit_zero_value(global.ty, code);
                } else if elements.len() == 1 {
                    let init_ty = self.get_expr_type(&elements[0], ctx);
                    self.compile_expr(&elements[0], ctx, code)?;
                    self.emit_conversion(&init_ty, global.ty, code);
                }
            }
            _ => {
                // Emit constant initialization ([basic.start.static]) directly.
                // It removes any ordering dependency on a variable-template
                // specialization synthesized after the referring global.
                let folded = crate::sema::constexpr::eval::eval_constexpr_with_sema(
                    init_expr,
                    self.sema,
                    Some(&self.sema.static_const_values),
                )
                .ok()
                .map(|value| {
                    crate::sema::constexpr::eval::convert_integral_constant(
                        value,
                        global.ty,
                        &self.sema.struct_sizes,
                    )
                });
                if let Some(value) = folded {
                    let ty = global.ty.strip_const().clone();
                    let literal = if ty.is_floating() {
                        Expr::FloatLiteral(value as f64, ty.clone())
                    } else {
                        Expr::IntLiteral(value, ty.clone())
                    };
                    self.compile_expr(&literal, ctx, code)?;
                    self.emit_conversion(&ty, global.ty, code);
                } else {
                    let init_ty = self.get_expr_type(init_expr, ctx);
                    self.compile_expr(init_expr, ctx, code)?;
                    self.emit_conversion(&init_ty, global.ty, code);
                }
            }
        }
        self.emit_store(global.ty, 0, code);
        Ok(())
    }

    /// Emits the initializer of one namespace-scope array.
    pub(in crate::codegen) fn compile_global_array_init(
        &mut self,
        global: &GlobalInit<'_>,
        elem_ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let list = match global.init.as_ref() {
            Some(Expr::InitializerList { elements, .. })
            | Some(Expr::TypedInitList { elements, .. }) => elements,
            _ => return Ok(()),
        };
        let Type::Array(_, total_count) = global.ty.strip_const() else {
            return Ok(());
        };
        let elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
        let mut cursor = InitCursor { list, idx: 0 };
        for i in 0..*total_count {
            let item_offset = global.offset + (i as u32) * elem_size;
            self.compile_global_field_elided(elem_ty, &mut cursor, item_offset, ctx, code)?;
        }
        Ok(())
    }

    /// Emits the constructor call or the field-wise initializer of one
    /// namespace-scope object.
    ///
    /// The attempts keep the original order: an explicit constructor call,
    /// then a constructor for the initializer list, then the default
    /// constructor, and finally the field-wise initialization.
    pub(in crate::codegen) fn compile_global_struct_init(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.emit_vtable_stores(&self.vtable_installs(sname), code, |code| {
            code.push(OP_I32_CONST);
            write_i32(code, global.offset as i32);
        });
        if let Some(init @ Expr::Identifier(source)) = global.init.as_ref()
            && self.global_offsets.contains_key(source)
            && let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
        {
            if self.emit_global_ctor(global, sname, std::slice::from_ref(init), ctx, code)? {
                self.emit_register_global_dtor(sname, global.offset, code);
                return Ok(());
            }
            for field in layout.fields {
                code.push(OP_I32_CONST);
                write_i32(code, (global.offset + field.offset as u32) as i32);
                let value = Expr::MemberAccess {
                    object: Box::new(Expr::Identifier(source.clone())),
                    member: field.name.clone(),
                    is_arrow: false,
                    pos: crate::ast::expr::ExprPos::new(0, 0),
                };
                let ty = self.get_expr_type(&value, ctx);
                self.compile_expr(&value, ctx, code)?;
                self.emit_conversion(&ty, &field.ty, code);
                self.emit_store(&field.ty, 0, code);
            }
            self.emit_register_global_dtor(sname, global.offset, code);
            return Ok(());
        }
        let handled = self.compile_global_ctor_call(global, sname, ctx, code)?
            || self.compile_global_list_ctor(global, sname, ctx, code)?
            || (global.init.is_none() && self.compile_global_default_ctor(global, sname, code)?);
        if !handled {
            self.compile_global_field_init(global, sname, ctx, code)?;
        }
        self.emit_register_global_dtor(sname, global.offset, code);
        Ok(())
    }

    /// Emits a constructor call for an explicitly initialized object.
    fn emit_global_ctor(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let arg_types: Vec<Type> = args
            .iter()
            .map(|arg| self.get_expr_type(arg, ctx))
            .collect();
        let Some((ctor_idx, sig)) =
            self.find_constructor_sig_with_args(sname, &arg_types, Some(args))
        else {
            return Ok(false);
        };
        code.push(OP_I32_CONST);
        write_i32(code, global.offset as i32);
        self.emit_ctor_call((ctor_idx, &sig), args, ctx, code)?;
        Ok(true)
    }

    /// Emits the constructor call of an explicitly initialized object.
    fn compile_global_ctor_call(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let Some(Expr::Call { callee, args, .. }) = global.init.as_ref() else {
            return Ok(false);
        };
        if !matches!(&**callee, Expr::Identifier(cname) if cname == sname) {
            return Ok(false);
        }
        self.emit_global_ctor(global, sname, args, ctx, code)
    }

    /// Emits the constructor call for an initializer list.
    fn compile_global_list_ctor(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let list = match global.init.as_ref() {
            Some(Expr::InitializerList { elements, .. })
            | Some(Expr::TypedInitList { elements, .. }) => elements,
            _ => return Ok(false),
        };
        self.emit_global_ctor(global, sname, list, ctx, code)
    }

    /// Emits the default constructor call of an object.
    fn compile_global_default_ctor(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let arg_types = Vec::new();
        let Some(ctor_idx) = self.find_constructor(sname, &arg_types) else {
            return Ok(false);
        };
        code.push(OP_I32_CONST);
        write_i32(code, global.offset as i32);
        code.push(OP_CALL);
        write_u32(code, ctor_idx);
        Ok(true)
    }

    /// Emits the field-wise initialization of one object.
    fn compile_global_field_init(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let list = match global.init.as_ref() {
            Some(Expr::InitializerList { elements, .. })
            | Some(Expr::TypedInitList { elements, .. }) => elements,
            _ => return Ok(()),
        };
        let Some(layout) = self.sema.struct_layouts.get(sname).cloned() else {
            return Ok(());
        };
        let mut field_idx = 0;
        let mut cursor = InitCursor { list, idx: 0 };
        for (base_name, base_off) in &layout.base_offsets {
            if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned()
                && matches!(
                    cursor.peek(),
                    Some(Expr::InitializerList { .. } | Expr::TypedInitList { .. })
                )
            {
                let base_ty = Type::Struct(base_name.clone());
                let base_global_offset = global.offset + *base_off as u32;
                self.compile_global_field_elided(
                    &base_ty,
                    &mut cursor,
                    base_global_offset,
                    ctx,
                    code,
                )?;
                field_idx += base_layout.fields.len();
            }
        }
        while field_idx < layout.fields.len() {
            let fld = &layout.fields[field_idx];
            let field_offset = global.offset + fld.offset as u32;
            if !cursor.is_empty() {
                self.compile_global_field_elided(&fld.ty, &mut cursor, field_offset, ctx, code)?;
            } else if let Some(default_init) = &fld.default_init {
                let item_ty = self.get_expr_type(default_init, ctx);
                code.push(OP_I32_CONST);
                write_i32(code, field_offset as i32);
                self.compile_expr(default_init, ctx, code)?;
                self.emit_conversion(&item_ty, &fld.ty, code);
                self.emit_store(&fld.ty, 0, code);
            } else {
                code.push(OP_I32_CONST);
                write_i32(code, field_offset as i32);
                self.emit_zero_value(&fld.ty, code);
                self.emit_store(&fld.ty, 0, code);
            }
            field_idx += 1;
        }
        Ok(())
    }

    /// Binds a reference with static storage to its referent. An lvalue or
    /// xvalue initializer names the object; a prvalue is materialized in a
    /// static slot so the reference outlives the initializing frame
    /// ([class.temporary]/6).
    pub(in crate::codegen) fn compile_static_reference_binding(
        &mut self,
        target: u32,
        referent_ty: &Type,
        init: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if self.is_expr_lvalue(init, ctx) || self.is_expr_xvalue(init, ctx) {
            self.compile_lvalue_addr(init, ctx, code)?;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
        } else {
            let slot = self.reserve_static_storage(referent_ty);
            let global = GlobalInit {
                ty: referent_ty,
                init: &Some(init.clone()),
                offset: slot,
            };
            if let Type::Struct(sname) = referent_ty.strip_const() {
                self.compile_global_struct_init(&global, sname, ctx, code)?;
            } else {
                self.compile_global_scalar_init(&global, init, ctx, code)?;
            }
            code.push(OP_I32_CONST);
            write_i32(code, slot as i32);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
        }
        code.push(OP_I32_CONST);
        write_i32(code, target as i32);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);
        Ok(())
    }

    fn compile_global_field_scalar(
        &mut self,
        target_ty: &Type,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut cur = init;
        while let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
            cur
        {
            if let Some(first) = elements.first() {
                cur = first;
            } else {
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
                self.emit_zero_value(target_ty, code);
                self.emit_store(target_ty, 0, code);
                return Ok(());
            }
        }
        let item_ty = self.get_expr_type(cur, ctx);
        code.push(OP_I32_CONST);
        write_i32(code, offset as i32);
        self.compile_expr(cur, ctx, code)?;
        self.emit_conversion(&item_ty, target_ty, code);
        self.emit_store(target_ty, 0, code);
        Ok(())
    }

    fn compile_global_field_braced(
        &mut self,
        target_ty: &Type,
        elements: &[Expr],
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut sub = InitCursor {
            list: elements,
            idx: 0,
        };
        if let Type::Array(elem_ty, len) = target_ty.strip_const() {
            let elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
            for i in 0..*len {
                let elem_offset = offset + (i as u32) * elem_size;
                self.compile_global_field_elided(elem_ty, &mut sub, elem_offset, ctx, code)?;
            }
        } else if let Type::Struct(sname) = target_ty.strip_const()
            && let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
        {
            let mut f_idx = 0;
            for (base_name, base_off) in &layout.base_offsets {
                if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned()
                    && matches!(
                        sub.peek(),
                        Some(Expr::InitializerList { .. } | Expr::TypedInitList { .. })
                    )
                {
                    let base_ty = Type::Struct(base_name.clone());
                    let base_offset = offset + *base_off as u32;
                    self.compile_global_field_elided(&base_ty, &mut sub, base_offset, ctx, code)?;
                    f_idx += base_layout.fields.len();
                }
            }
            while f_idx < layout.fields.len() {
                let fld = &layout.fields[f_idx];
                let fld_offset = offset + fld.offset as u32;
                self.compile_global_field_elided(&fld.ty, &mut sub, fld_offset, ctx, code)?;
                f_idx += 1;
            }
        }
        Ok(())
    }

    fn compile_global_field_elided(
        &mut self,
        target_ty: &Type,
        cursor: &mut InitCursor<'_>,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if cursor.is_empty() {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            self.emit_zero_value(target_ty, code);
            self.emit_store(target_ty, 0, code);
            return Ok(());
        }
        if target_ty.is_reference() {
            let referent = target_ty
                .deref_type()
                .cloned()
                .unwrap_or_else(|| target_ty.clone());
            let item = cursor.next().cloned();
            if let Some(item) = item {
                return self.compile_static_reference_binding(offset, &referent, &item, ctx, code);
            }
        }
        let next = cursor.peek();
        let braced = match next {
            Some(Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. }) => {
                Some(elements)
            }
            _ => None,
        };
        if let Type::Array(elem_ty, len) = target_ty.strip_const()
            && (braced.is_none()
                || next.is_some_and(|item| self.sema.is_subaggregate_element_init(elem_ty, item)))
        {
            let elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
            for i in 0..*len {
                let elem_offset = offset + (i as u32) * elem_size;
                self.compile_global_field_elided(elem_ty, cursor, elem_offset, ctx, code)?;
            }
            return Ok(());
        }
        if let Some(elements) = braced {
            if !matches!(target_ty.strip_const(), Type::Array(..) | Type::Struct(..))
                && let Some(item) = cursor.next()
            {
                return self.compile_global_field_scalar(target_ty, item, offset, ctx, code);
            }
            let res = self.compile_global_field_braced(target_ty, elements, offset, ctx, code);
            cursor.next();
            return res;
        }
        if let Type::Struct(sname) = target_ty.strip_const()
            && self.sema.is_cxx17_aggregate(sname)
            && let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
        {
            for fld in &layout.fields {
                let fld_offset = offset + fld.offset as u32;
                self.compile_global_field_elided(&fld.ty, cursor, fld_offset, ctx, code)?;
            }
            return Ok(());
        }
        if let Some(item) = cursor.next() {
            self.compile_global_field_scalar(target_ty, item, offset, ctx, code)?;
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            self.emit_zero_value(target_ty, code);
            self.emit_store(target_ty, 0, code);
        }
        Ok(())
    }
}
