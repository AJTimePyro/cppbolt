//! Local values held while evaluating a constexpr function body.

use super::eval::{ConstexprEnv, eval_integral_constexpr_with_env};
use super::values::ConstPointer;
use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
use crate::collections::HashMap;
use crate::diagnostics::CompileError;

/// Object-ID local frame held while evaluating a constexpr function body.
#[derive(Clone, Debug, Default)]
pub(crate) struct LocalFrame {
    pub scopes: super::heap::ScopeStack,
    pub this: Option<super::heap::Place>,
    pub return_float: bool,
}

/// Flattened integer and floating-point field values produced by constructor
/// evaluation for `globals.rs` and `field_scope.rs`.
#[derive(Clone, Debug, Default)]
pub(in crate::sema) struct FlatFields {
    pub(crate) ints: HashMap<String, i128>,
    pub(crate) floats: HashMap<String, f64>,
}

pub(in crate::sema) fn with_frame<T>(
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
    action: impl FnOnce(ConstexprEnv<'_>) -> T,
) -> T {
    let cell = std::cell::RefCell::new(std::mem::take(frame));
    let mut frame_env = env;
    frame_env.frame = Some(&cell);
    let result = action(frame_env);
    *frame = cell.into_inner();
    result
}

#[derive(Clone, Default)]
pub(crate) struct Bindings {
    pub(in crate::sema) return_float: bool,
    pub(crate) ints: HashMap<String, i128>,
    pub(crate) int_aliases: HashMap<String, String>,
    pub(crate) types: HashMap<String, crate::ast::types::Type>,
    pub(crate) pointers: HashMap<String, ConstPointer>,
    pub(crate) refs: HashMap<String, ConstPointer>,
    pub(crate) floats: HashMap<String, f64>,
    pub(crate) objects: HashMap<String, String>,
}

impl Bindings {
    pub(crate) fn int_key<'a>(&'a self, name: &'a str) -> &'a str {
        self.int_aliases.get(name).map_or(name, String::as_str)
    }

    pub(crate) fn int_value(&self, name: &str) -> Option<i128> {
        self.ints.get(self.int_key(name)).copied()
    }

    pub(in crate::sema) fn restore_declarations(&mut self, stmt: &Stmt, saved: &Self) {
        match &stmt.kind {
            StmtKind::VarDecl { name, .. } => {
                restore_symbol(&mut self.ints, &saved.ints, name);
                restore_symbol(&mut self.int_aliases, &saved.int_aliases, name);
                restore_symbol(&mut self.types, &saved.types, name);
                restore_symbol(&mut self.pointers, &saved.pointers, name);
                restore_symbol(&mut self.refs, &saved.refs, name);
                restore_symbol(&mut self.floats, &saved.floats, name);
                restore_symbol(&mut self.objects, &saved.objects, name);
            }
            StmtKind::VarDeclGroup(decls) => {
                for decl in decls {
                    self.restore_declarations(decl, saved);
                }
            }
            _ => {}
        }
    }
}

fn restore_symbol<T: Clone>(
    values: &mut HashMap<String, T>,
    saved: &HashMap<String, T>,
    name: &str,
) {
    let belongs_to_symbol = |key: &str| {
        key.strip_prefix(name)
            .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with(['.', '[']))
    };
    values.retain(|key, _| !belongs_to_symbol(key));
    values.extend(
        saved
            .iter()
            .filter(|(key, _)| belongs_to_symbol(key))
            .map(|(key, value)| (key.clone(), value.clone())),
    );
}

struct Scoped {
    constants: HashMap<String, i128>,
    pointers: HashMap<String, ConstPointer>,
    floats: HashMap<String, f64>,
}

fn scoped_values(env: ConstexprEnv<'_>, locals: &Bindings) -> Scoped {
    let mut constants = env.constants.cloned().unwrap_or_default();
    for (name, value) in &locals.ints {
        constants.insert(name.clone(), *value);
    }
    let mut pointers = env.pointers.cloned().unwrap_or_default();
    for (name, value) in &locals.pointers {
        pointers.insert(name.clone(), value.clone());
    }
    let mut floats = env.floats.cloned().unwrap_or_default();
    for (name, value) in &locals.floats {
        floats.insert(name.clone(), *value);
    }
    Scoped {
        constants,
        pointers,
        floats,
    }
}

pub(in crate::sema) fn with_locals<F, T>(env: ConstexprEnv<'_>, locals: &Bindings, action: F) -> T
where
    F: FnOnce(ConstexprEnv<'_>) -> T,
{
    let scoped = scoped_values(env, locals);
    let frame = std::cell::RefCell::new(locals.clone());
    let mut local_env = env;
    local_env.constants = Some(&scoped.constants);
    local_env.pointers = Some(&scoped.pointers);
    local_env.floats = Some(&scoped.floats);
    local_env.locals = Some(&frame);
    action(local_env)
}

/// Evaluates an expression with a mutable frame and writes side effects back
/// to `locals`. Assignments in value contexts use the same target rules as
/// statement-level assignments.
pub(in crate::sema) fn eval_with_locals(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    locals: &mut Bindings,
) -> Result<i128, CompileError> {
    with_mut_locals(env, locals, |env| {
        eval_integral_constexpr_with_env(expr, env)
    })
}

pub(in crate::sema) fn with_mut_locals<T>(
    env: ConstexprEnv<'_>,
    locals: &mut Bindings,
    action: impl FnOnce(ConstexprEnv<'_>) -> T,
) -> T {
    let scoped = scoped_values(env, locals);
    let frame = std::cell::RefCell::new(locals.clone());
    let mut local_env = env;
    local_env.constants = Some(&scoped.constants);
    local_env.pointers = Some(&scoped.pointers);
    local_env.floats = Some(&scoped.floats);
    local_env.locals = Some(&frame);
    let result = action(local_env);
    *locals = frame.into_inner();
    result
}

pub(in crate::sema) fn pointer_with_locals(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    locals: &mut Bindings,
) -> Option<ConstPointer> {
    with_mut_locals(env, locals, |local_env| {
        ConstPointer::from_expr(expr, &local_env)
    })
}

impl ConstexprEnv<'_> {
    pub(in crate::sema) fn lookup_in_namespace<T>(
        &self,
        name: &str,
        mut lookup: impl FnMut(&str) -> Option<T>,
    ) -> Option<T> {
        if let Some(global) = name.strip_prefix("::") {
            return lookup(global);
        }
        let mut scope = self.namespace;
        while let Some(namespace) = scope {
            if let Some(found) = lookup(&format!("{namespace}::{name}")) {
                return Some(found);
            }
            scope = namespace.rsplit_once("::").map(|(outer, _)| outer);
        }
        lookup(name)
    }
}
