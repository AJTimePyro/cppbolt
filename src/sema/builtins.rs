//! Registration of built-in function signatures.

use super::*;

impl Sema {
    pub(super) fn register_builtins(&mut self) {
        self.register_function(FunctionSig {
            qualifiers: FunctionQualifiers::default(),
            name: "printf".to_string(),
            mangled_name: "printf".to_string(),
            return_type: Type::Int,
            param_types: vec![Type::Pointer(Box::new(Type::Char))],
            default_args: vec![None],
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        });
        self.register_function(FunctionSig {
            qualifiers: FunctionQualifiers::default(),
            name: "std::printf".to_string(),
            mangled_name: "std::printf".to_string(),
            return_type: Type::Int,
            param_types: vec![Type::Pointer(Box::new(Type::Char))],
            default_args: vec![None],
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        });

        self.register_function(FunctionSig {
            qualifiers: FunctionQualifiers::default(),
            name: "malloc".to_string(),
            mangled_name: "malloc".to_string(),
            return_type: Type::Pointer(Box::new(Type::Void)),
            param_types: vec![Type::Int],
            default_args: vec![None],
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        });

        self.register_function(FunctionSig {
            qualifiers: FunctionQualifiers::default(),
            name: "free".to_string(),
            mangled_name: "free".to_string(),
            return_type: Type::Void,
            param_types: vec![Type::Pointer(Box::new(Type::Void))],
            default_args: vec![None],
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        });

        self.register_function(FunctionSig {
            qualifiers: FunctionQualifiers::default(),
            name: "__builtin_wasm_memory_size".to_string(),
            mangled_name: "__builtin_wasm_memory_size".to_string(),
            return_type: Type::Int,
            param_types: vec![Type::Int],
            default_args: vec![None],
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        });
    }

    pub(super) fn try_builtin_addressof(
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

    /// Resolves implicit global `::operator new`/`::operator delete` calls when
    /// `<new>` has not been included and no user overload exists.
    pub(super) fn try_implicit_alloc_call(
        &mut self,
        raw_name: &str,
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<(Type, Option<Expr>)>, CompileError> {
        let name = raw_name.strip_prefix("::").unwrap_or(raw_name);
        let is_new = name == "operator new" || name == "operator new[]";
        if !matches!(
            name,
            "operator new" | "operator new[]" | "operator delete" | "operator delete[]"
        ) {
            return Ok(None);
        }
        let alloc_tag = arg_types.get(1).is_some_and(|ty| {
            matches!(ty.strip_const().strip_reference(),
                Type::Struct(n) | Type::Enum(n)
                if n.contains("align_val_t") || n.contains("nothrow_t"))
        });
        if is_new && arg_types.len() == 2 && alloc_tag {
            return Ok(Some((Type::Pointer(Box::new(Type::Void)), None)));
        }
        if is_new
            && arg_types.len() == 3
            && arg_types.iter().skip(1).any(|ty| {
                matches!(ty.strip_const().strip_reference(), Type::Struct(n) | Type::Enum(n)
                    if n.contains("align_val_t") || n.contains("nothrow_t"))
            })
        {
            return Ok(Some((Type::Pointer(Box::new(Type::Void)), None)));
        }
        if !is_new
            && arg_types.len() == 3
            && arg_types.iter().skip(1).any(|ty| {
                matches!(ty.strip_const().strip_reference(), Type::Struct(n) | Type::Enum(n)
                    if n.contains("align_val_t") || n.contains("nothrow_t"))
            })
        {
            return Ok(Some((Type::Void, None)));
        }
        if self
            .find_call_candidates(raw_name, arg_types, false)
            .is_some()
        {
            return Ok(None);
        }
        let is_new = name == "operator new" || name == "operator new[]";
        if is_new && arg_types.len() == 1 {
            return Ok(Some((Type::Pointer(Box::new(Type::Void)), None)));
        }
        if !is_new && (arg_types.len() == 1 || arg_types.len() == 2) {
            return Ok(Some((Type::Void, None)));
        }
        Err(CompileError::new(
            format!("no matching function for call to '{name}'"),
            pos.line,
            pos.col,
        ))
    }

    /// Validates `operator new`/`operator new[]` lookup for a `new` expression.
    pub fn resolve_new_allocation_sig(
        &self,
        ty: &Type,
        (is_array, is_global): (bool, bool),
        placement: &[Expr],
        placement_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        let op_name = if is_array {
            "operator new[]"
        } else {
            "operator new"
        };
        let mut alloc_args = Vec::with_capacity(1 + placement_types.len());
        alloc_args.push(Type::UnsignedInt);
        alloc_args.extend_from_slice(placement_types);
        let mut alloc_exprs = Vec::with_capacity(1 + placement.len());
        alloc_exprs.push(Expr::BoolLiteral(false));
        alloc_exprs.extend(placement.iter().cloned());
        if !is_global && let Type::Struct(sname) = ty.strip_const() {
            let class_ops = self.find_method_overloads_in_class(sname, op_name, false);
            if !class_ops.is_empty() {
                // Extended alignment is tried first, then the ordinary form
                // for classes whose allocation function handles alignment itself.
                if ty.align_of(&self.struct_aligns) > 8 {
                    let mut aligned_args =
                        vec![Type::UnsignedInt, Type::Enum("align_val_t".to_string())];
                    aligned_args.extend_from_slice(placement_types);
                    let mut aligned_exprs =
                        vec![Expr::BoolLiteral(false), Expr::BoolLiteral(false)];
                    aligned_exprs.extend_from_slice(placement);
                    let sel = self.select_candidate(&class_ops, &aligned_exprs, &aligned_args);
                    if sel.ambiguous {
                        return Err(self.ambiguous_call(op_name, &aligned_args, pos));
                    }
                    if let Some((sig, _)) = sel.best {
                        return Ok(Some(sig.clone()));
                    }
                }
                let sel = self.select_candidate(&class_ops, &alloc_exprs, &alloc_args);
                if sel.ambiguous {
                    return Err(self.ambiguous_call(op_name, &alloc_args, pos));
                }
                if let Some((sig, _)) = sel.best {
                    return Ok(Some(sig.clone()));
                }
                return Err(CompileError::new(
                    format!("no matching '{sname}::{op_name}' for allocation"),
                    pos.line,
                    pos.col,
                ));
            }
        }
        if let Some(cands) = self.functions.get(op_name) {
            let sel = self.select_candidate(cands, &alloc_exprs, &alloc_args);
            if sel.ambiguous {
                return Err(self.ambiguous_call(op_name, &alloc_args, pos));
            }
            if let Some((sig, _)) = sel.best {
                return Ok(Some(sig.clone()));
            }
            if !placement_types.is_empty() {
                return Err(CompileError::new(
                    format!("no matching '{op_name}' for placement arguments"),
                    pos.line,
                    pos.col,
                ));
            }
        } else if placement_types.len() > 1
            || (placement_types.len() == 1 && !placement_types[0].is_pointer())
        {
            return Err(CompileError::new(
                format!("no matching '{op_name}' for placement arguments"),
                pos.line,
                pos.col,
            ));
        }
        Ok(None)
    }

    /// Resolves `operator delete`/`operator delete[]` for `delete` or constructor unwind.
    pub fn resolve_deallocation_sig(
        &self,
        ty: &Type,
        is_array: bool,
        is_global: bool,
        placement_types: &[Type],
    ) -> Option<FunctionSig> {
        let op_name = if is_array {
            "operator delete[]"
        } else {
            "operator delete"
        };
        let mut args = Vec::with_capacity(1 + placement_types.len());
        args.push(Type::Pointer(Box::new(Type::Void)));
        args.extend_from_slice(placement_types);
        let pick = |cands: &[FunctionSig]| -> Option<FunctionSig> {
            let dummy1 = vec![Expr::BoolLiteral(false); args.len()];
            let sel = self.select_candidate(cands, &dummy1, &args);
            if !sel.ambiguous
                && let Some((s, _)) = sel.best
            {
                return Some(s.clone());
            }
            if placement_types.is_empty() {
                let sized = [Type::Pointer(Box::new(Type::Void)), Type::UnsignedInt];
                let dummy2 = vec![Expr::BoolLiteral(false); 2];
                let sel2 = self.select_candidate(cands, &dummy2, &sized);
                if !sel2.ambiguous
                    && let Some((s, _)) = sel2.best
                {
                    return Some(s.clone());
                }
            }
            None
        };
        if !is_global && let Type::Struct(sname) = ty.strip_const() {
            let class_ops = self.find_method_overloads_in_class(sname, op_name, false);
            if !class_ops.is_empty() {
                return pick(&class_ops);
            }
        }
        if placement_types.is_empty() || !is_array {
            return self.functions.get(op_name).and_then(|c| pick(c));
        }
        None
    }

    pub(crate) fn resolve_array_placement_delete(
        &self,
        ty: &Type,
        is_global: bool,
        allocation: &FunctionSig,
    ) -> Option<FunctionSig> {
        let class_ops = match ty.strip_const() {
            Type::Struct(name) if !is_global => {
                self.find_method_overloads_in_class(name, "operator delete[]", false)
            }
            _ => Vec::new(),
        };
        let candidates = if class_ops.is_empty() {
            self.functions.get("operator delete[]")?
        } else {
            &class_ops
        };
        let params = allocation.param_types.get(1..)?;
        let mut matching =
            candidates.iter().filter(|sig| {
                sig.qualifiers.is_variadic == allocation.qualifiers.is_variadic
                    && sig.param_types.len() == allocation.param_types.len()
                    && sig.param_types.iter().skip(1).zip(params).all(|(a, b)| {
                        self.is_same_implicit_std_type(a.strip_const(), b.strip_const())
                    })
            });
        let sig = matching.next()?;
        matching
            .all(|other| other.mangled_name == sig.mangled_name)
            .then(|| sig.clone())
    }

    fn deduce_new_type(sema: &mut Sema, ty: &mut Type, args: &mut Vec<Expr>, pos: ExprPos) {
        let placeholder = match &*ty {
            Type::Struct(name) => Some(name.clone()),
            _ => None,
        };
        if let Some(name) = placeholder {
            let elements = match args.as_slice() {
                [Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. }] => {
                    Some(elements.clone())
                }
                _ => None,
            };
            let deduced = if let Some(elements) = elements {
                sema.deduce_from_elements(&name, &elements, pos)
            } else if args.len() > 1 {
                sema.deduce_from_elements(&name, args, pos)
            } else {
                sema.deduce_class_template_from_call(&name, args, pos)
            };
            if let Some(inst) = deduced {
                *ty = Type::Struct(inst);
            }
        }
    }

    fn unwrap_new_list(
        sema: &mut Sema,
        ty: &Type,
        args: &mut Vec<Expr>,
    ) -> Result<(), CompileError> {
        if let [Expr::InitializerList { elements, .. }] = args.as_mut_slice() {
            let aggregate = match ty.strip_const() {
                Type::Struct(sname) => sema.is_cxx17_aggregate(sname),
                _ => true,
            };
            if aggregate {
                *args = elements.clone();
            }
        }
        if let [
            Expr::InitializerList {
                elements,
                pos: list_pos,
            },
        ] = args.as_mut_slice()
            && let Type::Struct(sname) = ty.strip_const()
            && !sema.is_cxx17_aggregate(sname)
        {
            let mut probe_elements = elements.clone();
            if sema
                .find_initializer_list_constructor(sname, &mut probe_elements, *list_pos)?
                .is_none()
            {
                *args = elements.clone();
            }
        }
        Ok(())
    }

    fn analyze_new_non_array(
        &mut self,
        ty: &Type,
        args: &mut Vec<Expr>,
        pos: ExprPos,
    ) -> Result<Type, CompileError> {
        let was_braced_list = matches!(args.as_slice(), [Expr::InitializerList { .. }]);
        Self::unwrap_new_list(self, ty, args)?;
        let mut arg_types = Vec::new();
        for a in args.iter_mut() {
            arg_types.push(self.analyze_expr(a)?);
        }
        if let Type::Struct(sname) = ty.strip_const() {
            let copy_or_move_ctor = !was_braced_list
                && arg_types.len() == 1
                && matches!(
                    arg_types[0].strip_reference().strip_const(),
                    Type::Struct(arg_s)
                        if QualifiedName::new(arg_s).matches(QualifiedName::new(sname))
                            || self.is_subclass(arg_s, sname)
                );
            if self.is_cxx17_aggregate(sname) && !copy_or_move_ctor {
                self.resolve_list_init(ty, args, InitContext::DirectList, pos)?;
            } else {
                let _ = self.analyze_constructor_call(sname, args, &arg_types, pos)?;
            }
        }
        Ok(Type::Pointer(Box::new(ty.clone())))
    }

    pub(super) fn analyze_new(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        let Expr::New {
            ty,
            args,
            is_array,
            array_size,
            placement,
            is_global,
        } = expr
        else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expr"
            ));
        };

        let mut placement_types = Vec::with_capacity(placement.len());
        for p in placement.iter_mut() {
            placement_types.push(self.analyze_expr(p)?);
        }
        let pos = ExprPos::new(self.current_line, self.current_col);
        Self::deduce_new_type(self, ty, args, pos);
        self.resolve_and_instantiate_type(ty, pos.line, pos.col)?;
        self.resolve_new_allocation_sig(
            ty,
            (*is_array, *is_global),
            placement,
            &placement_types,
            pos,
        )?;
        if let Type::Struct(sname) = ty.strip_const()
            && let Some(layout) = self.struct_layouts.get(sname)
            && layout.is_abstract
        {
            return Err(CompileError::new(
                format!("Cannot allocate an object of abstract type '{}'", sname),
                self.current_line,
                self.current_col,
            ));
        }
        if *is_array {
            if let Some(s) = array_size {
                self.analyze_expr(s)?;
                if let Expr::IntLiteral(count, _) = &**s
                    && *count >= 0
                    && args.len() > *count as usize
                {
                    return Err(CompileError::new(
                        format!(
                            "excess elements in array initializer: expected at most {}, have {}",
                            count,
                            args.len()
                        ),
                        pos.line,
                        pos.col,
                    ));
                }
            }
            for a in args.iter_mut() {
                let a_ty = self.analyze_expr(a)?;
                self.check_narrowing(a, &a_ty, ty, pos)?;
            }
            Ok(Type::Pointer(Box::new(ty.clone())))
        } else {
            self.analyze_new_non_array(ty, args, pos)
        }
    }
}
