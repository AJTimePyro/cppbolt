//! Helpers for program analysis.

use crate::sema::*;

fn stmt_contains_return(s: &Stmt) -> Option<(usize, usize)> {
    match &s.kind {
        StmtKind::Return(_, _) => Some((s.line, s.col)),
        StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
            stmts.iter().find_map(stmt_contains_return)
        }
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => branches
            .iter()
            .find_map(|(_, b)| stmt_contains_return(b))
            .or_else(|| else_stmt.as_deref().and_then(stmt_contains_return)),
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::RangeFor { body, .. }
        | StmtKind::Switch { body, .. } => stmt_contains_return(body),
        StmtKind::Try { try_body, catches } => stmt_contains_return(try_body)
            .or_else(|| catches.iter().find_map(|c| stmt_contains_return(&c.body))),
        _ => None,
    }
}

/// Falling off the end of a constructor or destructor function-try-block handler
/// rethrows the handled exception ([except.handle] p15). Return statements in a
/// constructor function-try-block handler are forbidden by [except.handle] p17.
pub(in crate::sema) fn desugar_function_try_block(
    is_ctor: bool,
    is_dtor: bool,
    body: &mut Stmt,
) -> Result<(), CompileError> {
    if !is_ctor && !is_dtor {
        return Ok(());
    }
    let StmtKind::Try { catches, .. } = &mut body.kind else {
        return Ok(());
    };
    for clause in catches {
        if is_ctor && let Some((line, col)) = stmt_contains_return(&clause.body) {
            return Err(CompileError::new(
                "return statements cannot appear in a function-try-block handler of a constructor",
                line,
                col,
            ));
        }
        let (line, col) = (clause.body.line, clause.body.col);
        let rethrow = Stmt::new(StmtKind::Throw(None), line, col);
        if let StmtKind::Compound(stmts) = &mut clause.body.kind {
            stmts.push(rethrow);
        } else {
            let handler = std::mem::replace(
                clause.body.as_mut(),
                Stmt::new(StmtKind::Compound(vec![rethrow]), line, col),
            );
            let StmtKind::Compound(stmts) = &mut clause.body.kind else {
                unreachable!();
            };
            stmts.insert(0, handler);
        }
    }
    Ok(())
}

/// The body of an out-of-line definition is written against that definition's
/// parameter names, so they replace the in-class declaration's names.
pub(in crate::sema) fn merge_definition_parameter_names(
    existing: &mut [Param],
    definition: &[Param],
) {
    // Default arguments belong to the declaration and are written in its
    // parameter names; renaming would leave them unresolved.
    if existing.iter().any(|param| param.default_val.is_some()) {
        return;
    }
    for (existing_param, definition_param) in existing.iter_mut().zip(definition.iter()) {
        if !definition_param.name.is_empty() {
            existing_param.name = definition_param.name.clone();
        }
        if existing_param.default_val.is_none() {
            existing_param.default_val = definition_param.default_val.clone();
        }
    }
}

pub(in crate::sema) fn method_matches_out_of_class(
    m: &FunctionDecl,
    short_method: &str,
    params: &[Param],
    is_const: bool,
) -> bool {
    (m.name == short_method || m.name == format!("~{}", short_method))
        && m.params.len() == params.len()
        && m.is_const == is_const
        && m.body.is_none()
        && m.params.iter().zip(params).all(|(p1, p2)| p1.ty == p2.ty)
}

/// Collects class names used as complete objects (never through a pointer or
/// reference). Only those odr-use a destructor; Clang leaves a specialization
/// reached solely through a pointer uninstantiated.
pub(in crate::sema) fn collect_object_type(ty: &Type, out: &mut HashSet<String>) {
    match ty {
        Type::Struct(s) => {
            out.insert(s.clone());
        }
        Type::TemplateInstance { name, args } => {
            out.insert(format!(
                "{}<{}>",
                name,
                args.iter()
                    .map(|a| a.to_c_type())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        Type::Const(inner) | Type::Array(inner, _) => collect_object_type(inner, out),
        _ => {}
    }
}

pub(in crate::sema) fn collect_object_expr(expr: &Expr, out: &mut HashSet<String>) {
    if let Expr::New { ty, .. } = expr {
        collect_object_type(ty, out);
    }
}

pub(in crate::sema) fn collect_object_stmt(stmt: &Stmt, out: &mut HashSet<String>) {
    match &stmt.kind {
        StmtKind::VarDecl { ty, init, .. } => {
            collect_object_type(ty, out);
            if let Some(e) = init {
                collect_object_expr(e, out);
            }
        }
        StmtKind::StructuredBinding { ty, init, .. } => {
            collect_object_type(ty, out);
            collect_object_expr(init, out);
        }
        StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
            for s in stmts {
                collect_object_stmt(s, out);
            }
        }
        StmtKind::Expr(e) => collect_object_expr(e, out),
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => {
            for (_, s) in branches {
                collect_object_stmt(s, out);
            }
            if let Some(s) = else_stmt {
                collect_object_stmt(s, out);
            }
        }
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Switch { body, .. } => collect_object_stmt(body, out),
        StmtKind::RangeFor { decl, body, .. } => {
            collect_object_stmt(decl, out);
            collect_object_stmt(body, out);
        }
        _ => {}
    }
}

pub(in crate::sema) fn collect_object_use_classes(program: &Program) -> HashSet<String> {
    let mut out = HashSet::default();
    for decl in &program.declarations {
        match decl {
            Decl::GlobalVar { ty, .. } => collect_object_type(ty, &mut out),
            Decl::Function(f) => {
                if let Some(body) = &f.body {
                    collect_object_stmt(body, &mut out);
                }
            }
            Decl::StructDecl {
                base_classes,
                fields,
                static_fields,
                ..
            } => {
                out.extend(base_classes.iter().cloned());
                for (_, ty, _) in fields {
                    collect_object_type(ty, &mut out);
                }
                for (_, ty, _) in static_fields {
                    collect_object_type(ty, &mut out);
                }
            }
            _ => {}
        }
    }
    out
}

impl Sema {
    /// Resolves unqualified class-template names in a signature written inside
    /// a namespace to the spelling used by callers and overload resolution.
    pub(in crate::sema) fn qualify_signature_templates(&self, ty: &mut Type, owner: &str) {
        let Some((scope, _)) = owner.rsplit_once("::") else {
            return;
        };
        if self.struct_layouts.contains_key(scope) || self.class_templates.contains_key(scope) {
            return;
        }
        self.qualify_template_names_in_type(ty, scope);
    }

    fn qualify_template_name(
        name: &mut String,
        scope: &str,
        templates: &crate::collections::HashMap<String, (TemplateClass, Vec<TemplateParam>)>,
    ) {
        let index = name.find('<').unwrap_or(name.len());
        let (head, tail) = (&name[..index], &name[index..]);
        if !head.contains("::") && templates.contains_key(&format!("{scope}::{head}")) {
            *name = format!("{scope}::{head}{tail}");
        }
    }

    fn qualify_template_names_in_type(&self, ty: &mut Type, scope: &str) {
        match ty {
            Type::Const(inner)
            | Type::Pointer(inner)
            | Type::Reference(inner)
            | Type::RvalueReference(inner)
            | Type::Array(inner, _)
            | Type::DependentArray(inner, _) => self.qualify_template_names_in_type(inner, scope),
            Type::Struct(name) => Self::qualify_template_name(name, scope, &self.class_templates),
            Type::TemplateInstance { name, args } => {
                for arg in args.iter_mut() {
                    self.qualify_template_names_in_type(arg, scope);
                }
                Self::qualify_template_name(name, scope, &self.class_templates);
            }
            Type::Function {
                return_type,
                param_types,
                ..
            } => {
                self.qualify_template_names_in_type(return_type, scope);
                for param in param_types.iter_mut() {
                    self.qualify_template_names_in_type(param, scope);
                }
            }
            Type::MemberPointer { member_type, .. }
            | Type::BoundMemberFunction { member_type, .. } => {
                self.qualify_template_names_in_type(member_type, scope)
            }
            _ => {}
        }
    }

    /// Registers a friend function template for ADL on one class. The dedup
    /// keeps repeated declarations and instantiations from adding the same
    /// candidate twice.
    pub(in crate::sema) fn register_hidden_friend_template(
        &mut self,
        class_name: &str,
        decl: FunctionDecl,
        params: Vec<TemplateParam>,
    ) {
        let plain = QualifiedName::new(class_name).plain().to_string();
        for key in [class_name.to_string(), plain] {
            let list = self.hidden_friend_templates.entry(key).or_default();
            if !list
                .iter()
                .any(|(d, _)| d.params == decl.params && d.return_type == decl.return_type)
            {
                list.push((decl.clone(), params.clone()));
            }
        }
    }

    /// Records a bodyless friend function template declaration so the
    /// matching out-of-line definition can reach non-public members.
    ///
    /// shortcut: grants match on the plain function name, which is enough for
    /// operator friends; refine to a signature match if overloads need
    /// distinct access.
    pub(in crate::sema) fn grant_friend_template_access(
        &mut self,
        class_name: &str,
        func: &FunctionDecl,
    ) {
        let plain = QualifiedName::new(class_name).plain().to_string();
        let granted = QualifiedName::new(&func.name).plain().to_string();
        for key in [class_name.to_string(), plain] {
            let list = self.friend_template_names.entry(key).or_default();
            if !list.contains(&granted) {
                list.push(granted.clone());
            }
        }
    }

    /// Records that `friend_name` may access the non-public members of
    /// `class_name` ([class.friend]). A bare template name in the set grants
    /// every specialization.
    pub(in crate::sema) fn register_class_friend(&mut self, class_name: &str, friend_name: &str) {
        if friend_name.is_empty() {
            return;
        }
        let plain = QualifiedName::new(class_name).plain().to_string();
        let mut keys = vec![class_name.to_string()];
        if plain != class_name {
            keys.push(plain);
        }
        for key in keys {
            let friends = self.friend_classes.entry(key).or_default();
            if !friends.iter().any(|name| name == friend_name) {
                friends.push(friend_name.to_string());
            }
        }
    }

    /// Registers a friend type declared in a class. A friend type that still
    /// names a template-id is resolved first so the recorded name is canonical.
    pub(in crate::sema) fn register_friend_type(
        &mut self,
        class_name: &str,
        friend_type: &crate::ast::FriendType,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        match friend_type {
            crate::ast::FriendType::AllSpecializations(name) => {
                self.register_class_friend(class_name, name);
            }
            crate::ast::FriendType::Type(ty) => {
                let mut ty = ty.clone();
                if ty.to_c_type().contains('<') {
                    self.resolve_and_instantiate_type(&mut ty, pos.0, pos.1)?;
                }
                self.register_class_friend(class_name, &ty.to_c_type());
            }
        }
        Ok(())
    }

    /// Registers one friend function under its mangled name and associates it
    /// with the given class for ADL. Returns the mangled name and the resolved
    /// declaration so the caller can emit its body.
    pub(in crate::sema) fn register_friend_function(
        &mut self,
        class_name: &str,
        mut func: FunctionDecl,
    ) -> Result<(String, FunctionDecl), CompileError> {
        if func.template_params.is_empty() {
            self.refresh_noexcept_checked(&mut func)?;
        } else {
            self.refresh_noexcept(&mut func);
        }
        self.resolve_and_instantiate_type(&mut func.return_type, func.line, func.col)?;
        for p in &mut func.params {
            self.resolve_and_instantiate_type(&mut p.ty, func.line, func.col)?;
        }
        let mangled = self.mangle_decl_name(&func.name, &func.params, func.qualifiers.is_variadic);
        self.record_noexcept_expr(&mangled, &func);
        let sig = FunctionSig {
            qualifiers: func.qualifiers,
            name: func.name.clone(),
            mangled_name: mangled.clone(),
            return_type: func.return_type.clone(),
            param_types: func.params.iter().map(|p| p.ty.clone()).collect(),
            default_args: func.params.iter().map(|p| p.default_val.clone()).collect(),
            is_static: false,
            is_explicit: false,
            ref_qualifier: func.ref_qualifier,
            declaring_class: Some(class_name.to_string()),
        };
        // Only the mangled spelling is reachable by ordinary lookup; the
        // source name is reserved for ADL.
        self.functions
            .entry(mangled.clone())
            .or_default()
            .push(sig.clone());
        let plain = crate::QualifiedName::new(class_name).plain().to_string();
        let keys = if plain == class_name {
            vec![class_name.to_string()]
        } else {
            vec![class_name.to_string(), plain]
        };
        for key in keys {
            self.hidden_friends
                .entry(key)
                .or_default()
                .push(sig.clone());
        }
        // A friend function may access the class's non-public members.
        self.grant_friend_template_access(class_name, &func);
        Ok((mangled, func))
    }

    /// Registers the static fields and methods of a class.
    ///
    /// Non-template method signatures are completed like free function
    /// signatures, so template types in their parameter and return types are
    /// instantiated before overload lookup sees them.
    pub(in crate::sema) fn register_struct_declarations(
        &mut self,
        name: &str,
        methods: &mut [FunctionDecl],
        static_fields: &[(String, Type, Option<Expr>)],
    ) -> Result<(), CompileError> {
        for sf in static_fields {
            let qual_name = format!("{}::{}", name, sf.0);
            let sym = VarSymbol {
                name: qual_name.clone(),
                ty: sf.1.clone(),
                is_global: true,
                is_param: false,
                stack_offset: 0,
            };
            self.global_vars.insert(qual_name.clone(), sym.clone());
            if let Some(alias) = QualifiedName::new(&qual_name).implicit_alias() {
                self.global_vars.insert(alias.to_string(), sym);
            }
        }
        let previous_class = self.current_class.replace(name.to_string());
        let class_is_template = self.class_templates.contains_key(name)
            || self
                .class_templates
                .contains_key(QualifiedName::new(name).plain());
        for m in methods.iter_mut() {
            if !m.template_params.is_empty() {
                self.member_templates
                    .entry(name.to_string())
                    .or_default()
                    .push(m.clone());
                let plain = QualifiedName::new(name).plain();
                if plain != name {
                    self.member_templates
                        .entry(plain.to_string())
                        .or_default()
                        .push(m.clone());
                }
                continue;
            }
            if class_is_template {
                self.refresh_noexcept(m);
            } else {
                self.refresh_noexcept_checked(m)?;
            }
            self.resolve_and_instantiate_type(&mut m.return_type, m.line, m.col)?;
            for param in &mut m.params {
                self.resolve_and_instantiate_type(&mut param.ty, m.line, m.col)?;
            }
            self.register_struct_method(name, m);
        }
        self.current_class = previous_class;
        Ok(())
    }

    /// The return type of a registered signature, after any deduction.
    pub(in crate::sema) fn registered_return_type(&self, mangled_name: &str) -> Option<Type> {
        self.functions
            .values()
            .flatten()
            .find(|sig| sig.mangled_name == mangled_name)
            .map(|sig| sig.return_type.clone())
    }

    pub(in crate::sema) fn register_struct_method(&mut self, class_name: &str, m: &FunctionDecl) {
        let params = Self::method_parameters(class_name, m);
        let qual_name = format!("{}::{}", class_name, m.name);
        let mangled = self.mangle_method(
            &qual_name,
            &params,
            m.ref_qualifier,
            m.qualifiers.is_variadic,
        );
        if m.qualifiers.is_deleted {
            self.deleted_functions.insert(mangled.clone());
        }
        self.record_noexcept_expr(&mangled, m);
        let mut quals = m.qualifiers;
        quals.is_const = m.is_const;
        let sig = FunctionSig {
            qualifiers: quals,
            name: m.name.clone(),
            mangled_name: mangled,
            return_type: m.return_type.clone(),
            param_types: params.iter().map(|p| p.ty.clone()).collect(),
            default_args: params.iter().map(|p| p.default_val.clone()).collect(),
            is_static: m.is_static,
            is_explicit: m.is_explicit,
            ref_qualifier: m.ref_qualifier,
            declaring_class: Some(class_name.to_string()),
        };
        self.register_member_function(sig.clone());
        let mut add = |key: String| {
            let list = self.functions.entry(key).or_default();
            if !list
                .iter()
                .any(|existing| existing.mangled_name == sig.mangled_name)
            {
                list.push(sig.clone());
            }
        };
        add(qual_name);
        let short = QualifiedName::new(class_name).class_short_name();
        if m.name == class_name {
            add(format!("{}::{}", class_name, short));
        } else if m.name == format!("~{}", class_name) {
            add(format!("{}::~{}", class_name, short));
        }
    }

    pub(in crate::sema) fn analyze_initializer(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        match expr {
            Expr::InitializerList { elements, .. } => {
                for item in elements {
                    self.analyze_expr(item)?;
                }
                Ok(Type::Void)
            }
            Expr::TypedInitList { ty, elements, pos } => {
                let p = *pos;
                self.resolve_and_instantiate_type(ty, p.line, p.col)?;
                let explicit_ty = ty.clone();
                self.resolve_list_init(&explicit_ty, elements, InitContext::DirectList, p)
            }
            _ => Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            )),
        }
    }
}
