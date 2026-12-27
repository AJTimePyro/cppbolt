//! Initialization of the namespace-scope objects.
//!
//! They are dynamically initialized before `main`'s body; their destructors
//! are queued and run in reverse order.

mod fields;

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
        let Type::Array(_, total_count) = global.ty.strip_const() else {
            return Ok(());
        };
        if let Some(Expr::StringLiteral(text)) = global.init.as_ref()
            && matches!(
                elem_ty.strip_const(),
                Type::Char | Type::SignedChar | Type::UnsignedChar
            )
        {
            // [dcl.init.string]: the literal and its terminating null initialize
            // the first elements; the rest stay zero from static initialization.
            let bytes = text.as_bytes();
            let count = (bytes.len() + 1).min(*total_count);
            for i in 0..count {
                code.push(OP_I32_CONST);
                write_i32(code, (global.offset + i as u32) as i32);
                code.push(OP_I32_CONST);
                write_i32(code, bytes.get(i).copied().unwrap_or(0) as i32);
                self.emit_store(elem_ty, 0, code);
            }
            return Ok(());
        }
        if let Some(text) = Self::wide_string_init_text(global.init.as_ref(), elem_ty) {
            let wide_elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
            let mut values: Vec<i32> = if matches!(elem_ty.strip_const(), Type::Char16) {
                crate::ast::expr::utf16_code_units(text)
                    .iter()
                    .map(|u| *u as i32)
                    .collect()
            } else {
                text.chars().map(|c| c as i32).collect()
            };
            values.push(0);
            for (i, value) in values.iter().take(*total_count).enumerate() {
                code.push(OP_I32_CONST);
                write_i32(code, (global.offset + i as u32 * wide_elem_size) as i32);
                code.push(OP_I32_CONST);
                write_i32(code, *value);
                self.emit_store(elem_ty, 0, code);
            }
            return Ok(());
        }
        let list = match global.init.as_ref() {
            Some(Expr::InitializerList { elements, .. })
            | Some(Expr::TypedInitList { elements, .. }) => elements,
            _ => return Ok(()),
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
        self.emit_vbptr_stores(sname, true, code, |code| {
            code.push(OP_I32_CONST);
            write_i32(code, global.offset as i32);
        });
        if let Some(init @ Expr::Identifier(source)) = global.init.as_ref()
            && self.global_offsets.contains_key(source)
            && let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
        {
            if self.emit_global_ctor(global.offset, sname, std::slice::from_ref(init), ctx, code)? {
                self.emit_register_global_dtor(sname, global.offset, code);
                return Ok(());
            }
            for field in layout.fields {
                let field_offset = global.offset + field.offset as u32;
                let value = Expr::MemberAccess {
                    object: Box::new(Expr::Identifier(source.clone())),
                    member: field.name.clone(),
                    is_arrow: false,
                    pos: crate::ast::expr::ExprPos::new(0, 0),
                };
                self.compile_global_field_scalar(&field.ty, &value, field_offset, ctx, code)?;
            }
            self.emit_register_global_dtor(sname, global.offset, code);
            return Ok(());
        }
        let mut handled = self.compile_global_ctor_call(global, sname, ctx, code)?
            || self.compile_global_list_ctor(global, sname, ctx, code)?
            || (global.init.is_none()
                && self.compile_global_default_ctor(global, sname, ctx, code)?);
        if !handled && let Some(init) = global.init {
            // Copy-initialization from one value: select a constructor like a
            // local variable would ([dcl.init]/17.6).
            handled =
                self.emit_global_ctor(global.offset, sname, std::slice::from_ref(init), ctx, code)?;
        }
        let emitted = if handled {
            true
        } else {
            self.compile_global_field_init(global, sname, ctx, code)?
        };
        if emitted {
            self.emit_register_global_dtor(sname, global.offset, code);
        }
        Ok(())
    }

    /// Emits a constructor call for an explicitly initialized object.
    fn emit_global_ctor(
        &mut self,
        offset: u32,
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
        write_i32(code, offset as i32);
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
        self.emit_global_ctor(global.offset, sname, args, ctx, code)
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
        self.emit_global_ctor(global.offset, sname, list, ctx, code)
    }

    /// Emits the default constructor call of an object.
    fn compile_global_default_ctor(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let arg_types = Vec::new();
        let Some((ctor_idx, sig)) = self.find_constructor_sig(sname, &arg_types) else {
            return Ok(false);
        };
        code.push(OP_I32_CONST);
        write_i32(code, global.offset as i32);
        // Fill defaulted parameters (e.g. a lone `bool = false`): a bare
        // call would leave the stack short for 2+-parameter constructors.
        self.emit_ctor_call((ctor_idx, &sig), &[], ctx, code)?;
        Ok(true)
    }
}
