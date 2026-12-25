//! Builtin function signatures and intrinsic call analysis.

use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn register_builtins(&mut self) {
        let void_ptr = Type::Pointer(Box::new(Type::Void));
        for (name, return_type, param_type) in [
            ("printf", Type::Int, Type::Pointer(Box::new(Type::Char))),
            (
                "std::printf",
                Type::Int,
                Type::Pointer(Box::new(Type::Char)),
            ),
            ("malloc", void_ptr.clone(), Type::Int),
            ("free", Type::Void, void_ptr.clone()),
            ("__builtin_wasm_memory_size", Type::Int, Type::Int),
        ] {
            self.register_function(FunctionSig {
                qualifiers: FunctionQualifiers::default(),
                name: name.to_string(),
                mangled_name: name.to_string(),
                return_type,
                param_types: vec![param_type],
                default_args: vec![None],
                is_static: false,
                is_explicit: false,
                ref_qualifier: RefQualifier::None,
                declaring_class: None,
            });
        }
        self.register_function(FunctionSig {
            qualifiers: FunctionQualifiers::default(),
            name: "__builtin_va_start".to_string(),
            mangled_name: "__builtin_va_start".to_string(),
            return_type: void_ptr,
            param_types: vec![],
            default_args: vec![],
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        });
    }

    pub(in crate::sema) fn try_builtin_addressof(
        &self,
        name: &str,
        args: &[Expr],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<(Type, Option<Expr>)>, CompileError> {
        if name != "__builtin_addressof" {
            return Ok(None);
        }
        if args.len() != 1 {
            return Err(CompileError::new(
                "__builtin_addressof requires 1 argument",
                pos.line,
                pos.col,
            ));
        }
        if !args[0].is_lvalue() && !arg_types[0].is_lvalue_reference() {
            return Err(CompileError::new(
                "cannot take the address of an rvalue",
                pos.line,
                pos.col,
            ));
        }
        let ptr_ty = if matches!(&arg_types[0], Type::Pointer(inner) if matches!(&**inner, Type::Function { .. }))
            && matches!(&args[0], Expr::Identifier(_))
        {
            arg_types[0].clone()
        } else {
            Type::Pointer(Box::new(arg_types[0].strip_reference().clone()))
        };
        Ok(Some((ptr_ty, None)))
    }

    pub(in crate::sema) fn try_builtin_ctzg(
        &self,
        name: &str,
        args: &[Expr],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<(Type, Option<Expr>)>, CompileError> {
        if name != "__builtin_ctzg" {
            return Ok(None);
        }
        if args.is_empty() || args.len() > 2 {
            return Err(CompileError::new(
                "__builtin_ctzg requires 1 or 2 arguments",
                pos.line,
                pos.col,
            ));
        }
        let arg0_ty = arg_types[0].strip_reference().strip_const();
        if !arg0_ty.is_integer()
            || arg0_ty.is_signed()
            || matches!(arg0_ty, Type::Bool | Type::Enum(_))
        {
            return Err(CompileError::new(
                "__builtin_ctzg requires an unsigned integer first argument",
                pos.line,
                pos.col,
            ));
        }
        if args.len() == 2 && !arg_types[1].strip_reference().strip_const().is_integer() {
            return Err(CompileError::new(
                "__builtin_ctzg requires an integer second argument",
                pos.line,
                pos.col,
            ));
        }
        Ok(Some((Type::Int, None)))
    }

    pub(in crate::sema) fn try_builtin_mul_overflow(
        &self,
        name: &str,
        args: &[Expr],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<(Type, Option<Expr>)>, CompileError> {
        if name != "__builtin_mul_overflow" {
            return Ok(None);
        }
        if args.len() != 3 {
            return Err(CompileError::new(
                "__builtin_mul_overflow requires 3 arguments",
                pos.line,
                pos.col,
            ));
        }
        if !arg_types[0].strip_reference().strip_const().is_integer()
            || !arg_types[1].strip_reference().strip_const().is_integer()
        {
            return Err(CompileError::new(
                "__builtin_mul_overflow requires integer multiplicands",
                pos.line,
                pos.col,
            ));
        }
        let res_ptr_ty = arg_types[2].strip_reference().strip_const();
        let valid_ptr = matches!(
            res_ptr_ty,
            Type::Pointer(inner) if !inner.is_const() && inner.strip_const().is_integer()
        );
        if !valid_ptr {
            return Err(CompileError::new(
                "__builtin_mul_overflow requires a pointer to a non-const integer as its third argument",
                pos.line,
                pos.col,
            ));
        }
        Ok(Some((Type::Bool, None)))
    }

    /// Floating constants the C math headers spell as compiler builtins.
    ///
    /// `__builtin_nan` takes a payload string; cppbolt has one quiet NaN per
    /// width, so the payload is ignored.
    pub(crate) fn try_builtin_float_constant(name: &str) -> Option<(Type, Expr)> {
        let (value, ty) = match name {
            "__builtin_huge_val" | "__builtin_inf" => (f64::INFINITY, Type::Double),
            "__builtin_huge_valf" | "__builtin_inff" => (f64::INFINITY, Type::Float),
            "__builtin_huge_vall" | "__builtin_infl" => (f64::INFINITY, Type::LongDouble),
            "__builtin_nan" => (f64::NAN, Type::Double),
            "__builtin_nanf" => (f64::NAN, Type::Float),
            "__builtin_nanl" => (f64::NAN, Type::LongDouble),
            _ => return None,
        };
        Some((ty.clone(), Expr::FloatLiteral(value, ty)))
    }
}
