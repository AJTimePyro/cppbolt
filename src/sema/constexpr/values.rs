//! Non-integral compile-time values used by constant evaluation.

use super::eval::{ConstexprEnv, eval_integral_constexpr_with_env};
use super::heap::{ConstHeap, ConstValue, Place, PlaceStep};
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;

const INVALID: &str = "expression is not an integer constant expression";

/// Identity of a pointer or member-pointer constant. An object pointer keeps
/// the object's identity plus an element offset, so arithmetic follows C++17
/// array semantics instead of becoming numeric address arithmetic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstPointer {
    Null,
    Object(String, i64),
    Member(String, String),
    Slot(Place, i64),
}

impl ConstPointer {
    pub(in crate::sema) fn supports_type(ty: &Type) -> bool {
        matches!(
            ty.strip_const(),
            Type::Pointer(_) | Type::MemberPointer { .. }
        )
    }

    fn addressof(inner: &Expr, env: &ConstexprEnv<'_>) -> Option<Self> {
        if let Some(heap_cell) = env.heap
            && let Some((place, offset)) = resolve_place(inner, *env)
        {
            let heap = heap_cell.borrow();
            if let Expr::Identifier(name) = inner
                && offset == 0
                && let Some(id) = env.slot_object_id(name)
                && let Some(slot) = heap.get(id)
            {
                if matches!(slot.value, ConstValue::Ref(_)) {
                    let target = heap.unwrap_ref(&place)?;
                    return Some(Self::Slot(target, 0));
                }
                if let ConstValue::Pointer(
                    ptr @ (ConstPointer::Object(_, _) | ConstPointer::Member(_, _)),
                ) = &slot.value
                {
                    return Some(ptr.clone());
                }
            }
            let (_, is_const) = heap.resolve_slot(&place, offset)?;
            return Some(Self::Slot(place.with_const_access(is_const), offset));
        }
        match inner {
            Expr::Identifier(name) => Some(match name.rsplit_once("::") {
                Some((class, member))
                    if env
                        .sema
                        .is_none_or(|sema| !sema.global_vars.contains_key(name)) =>
                {
                    Self::Member(class.to_string(), member.to_string())
                }
                _ => Self::Object(name.clone(), 0),
            }),
            Expr::ArraySubscript { array, index, .. } => match &**array {
                Expr::Identifier(name) => {
                    Some(Self::Object(name.clone(), int_constant(index, env)?))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn offset(self, by: i64) -> Option<Self> {
        match self {
            Self::Object(name, offset) => Some(Self::Object(name, offset.checked_add(by)?)),
            Self::Slot(place, offset) => Some(Self::Slot(place, offset.checked_add(by)?)),
            _ => None,
        }
    }

    /// Reads a pointer-valued operand from an expression. Integral operands
    /// are left to the integer evaluator.
    pub(in crate::sema) fn from_expr(expr: &Expr, env: &ConstexprEnv<'_>) -> Option<Self> {
        match expr {
            Expr::This => env
                .frame?
                .borrow()
                .this
                .clone()
                .map(|place| Self::Slot(place, 0)),
            Expr::Identifier(name) => {
                if env.heap.is_some()
                    && let Some(id) = env.slot_object_id(name)
                {
                    return pointer_from_place(&Place::root(id), *env);
                }
                env.lookup_in_namespace(name, |key| env.pointers?.get(key).cloned())
            }
            Expr::MemberAccess {
                object,
                member,
                is_arrow,
                ..
            } => {
                if env.heap.is_some() && env.frame.is_some() {
                    let base = if *is_arrow {
                        let ConstPointer::Slot(base, 0) = Self::from_expr(object, env)? else {
                            return None;
                        };
                        base
                    } else {
                        let (base, 0) = resolve_place(object, *env)? else {
                            return None;
                        };
                        base
                    };
                    return pointer_from_place(&base.field(member), *env);
                }
                None
            }
            Expr::Unary {
                op: UnaryOp::AddrOf,
                expr: inner,
                ..
            } => Self::addressof(inner, env),
            Expr::Call { callee, args, .. }
                if matches!(&**callee, Expr::Identifier(n) if n == "__builtin_addressof")
                    && args.len() == 1 =>
            {
                Self::addressof(&args[0], env)
            }
            Expr::Call { callee, args, .. }
                if env.call_depth < MAX_CONSTEXPR_CALL_DEPTH
                    && super::types::local_expression_type(expr, *env)
                        .is_none_or(|ty| Self::supports_type(&ty)) =>
            {
                super::calls::eval_constexpr_pointer_call(callee, args, *env).ok()
            }
            Expr::Binary {
                op, left, right, ..
            } => match op {
                BinaryOp::Add | BinaryOp::Sub => {
                    let pointer = Self::from_expr(left, env)?;
                    let amount = int_constant(right, env)?;
                    pointer.offset(if *op == BinaryOp::Add {
                        amount
                    } else {
                        amount.checked_neg()?
                    })
                }
                _ => None,
            },
            Expr::Cast { expr, .. } => Self::from_expr(expr, env),
            _ => None,
        }
    }
}

fn pointer_from_place(place: &Place, env: ConstexprEnv<'_>) -> Option<ConstPointer> {
    let heap = env.heap?.borrow();
    let (id, is_const) = heap.resolve(place)?;
    let slot = heap.get(id)?;
    match &slot.value {
        ConstValue::Pointer(ptr) => Some(ptr.clone()),
        ConstValue::Array { .. } => Some(ConstPointer::Slot(
            place.clone().with_const_access(is_const),
            0,
        )),
        _ => None,
    }
}

fn normalize_array_index(heap: &ConstHeap, base: Place, offset: i64) -> (Place, i64) {
    let Ok(idx) = usize::try_from(offset) else {
        return (base, offset);
    };
    let Some(unwrapped) = heap.unwrap_ref(&base) else {
        return (base, offset);
    };
    if let Some(PlaceStep::Index(base_idx)) = unwrapped.path.last() {
        let Some(new_idx) = base_idx.checked_add(idx) else {
            return (base, offset);
        };
        let mut path = unwrapped.path[..unwrapped.path.len() - 1].to_vec();
        path.push(PlaceStep::Index(new_idx));
        let candidate = Place {
            root: unwrapped.root,
            path,
            const_access: unwrapped.const_access,
        };
        if heap.resolve(&candidate).is_some() {
            return (candidate, 0);
        }
        return (base, offset);
    }
    if let Some((id, is_const)) = heap.resolve(&unwrapped)
        && let Some(slot) = heap.get(id)
        && matches!(slot.value, ConstValue::Array { ref elements, .. } if idx < elements.len())
    {
        return (unwrapped.index(idx).with_const_access(is_const), 0);
    }
    (base, offset)
}

/// Resolves an lvalue expression to a `Place` and signed element offset when
/// the object-ID heap and local frame are active. Prvalue objects do not
/// resolve here so assignment targets (`B{9}.x = 1`) remain rejected; read
/// paths call `materialize_prvalue_place` explicitly.
pub(in crate::sema) fn resolve_place(expr: &Expr, env: ConstexprEnv<'_>) -> Option<(Place, i64)> {
    let heap_cell = env.heap?;
    let frame_cell = env.frame?;
    match expr {
        Expr::This => frame_cell.borrow().this.clone().map(|p| (p, 0)),
        Expr::Identifier(name) => {
            let frame = frame_cell.borrow();
            if let Some(id) = frame.scopes.lookup(name) {
                return Some((Place::root(id), 0));
            }
            if let Some(this_place) = &frame.this {
                let field_place = this_place.field(name);
                if heap_cell.borrow().resolve(&field_place).is_some() {
                    return Some((field_place, 0));
                }
            }
            None
        }
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            ..
        } => {
            let base = if *is_arrow {
                let ConstPointer::Slot(base, off) = ConstPointer::from_expr(object, &env)? else {
                    return None;
                };
                if off == 0 {
                    base
                } else {
                    let (norm, rem) = normalize_array_index(&heap_cell.borrow(), base, off);
                    if rem != 0 {
                        return None;
                    }
                    norm
                }
            } else {
                let (base, 0) = resolve_place(object, env)? else {
                    return None;
                };
                base
            };
            Some((base.field(member), 0))
        }
        Expr::ArraySubscript { array, index, .. } => {
            let idx = i64::try_from(eval_integral_constexpr_with_env(index, env).ok()?).ok()?;
            let (base, total_off) = if let Some(ConstPointer::Slot(base, base_off)) =
                ConstPointer::from_expr(array, &env)
            {
                (base, base_off.checked_add(idx)?)
            } else {
                let (base, 0) = resolve_place(array, env)? else {
                    return None;
                };
                (base, idx)
            };
            Some(normalize_array_index(&heap_cell.borrow(), base, total_off))
        }
        Expr::Unary {
            op: UnaryOp::Deref,
            expr: inner,
            ..
        } => match ConstPointer::from_expr(inner, &env)? {
            ConstPointer::Slot(place, offset) => Some((place, offset)),
            _ => None,
        },
        _ => None,
    }
}

fn int_constant(expr: &Expr, env: &ConstexprEnv<'_>) -> Option<i64> {
    match expr {
        Expr::IntLiteral(value, _) => i64::try_from(*value).ok(),
        Expr::Identifier(name) => {
            if env.heap.is_some()
                && let Some(id) = env.slot_object_id(name)
            {
                let place = Place::root(id);
                if let Some(v) = env.slot_int(&place).and_then(|v| i64::try_from(v).ok()) {
                    return Some(v);
                }
                if let Some(heap_cell) = env.heap
                    && let Some(ConstValue::Pointer(ConstPointer::Object(gname, offset))) =
                        heap_cell.borrow().get(id).map(|s| &s.value)
                {
                    let key = format!("[{}]", offset);
                    return env
                        .object_fields(gname)
                        .and_then(|values| values.get(&key))
                        .copied()
                        .or_else(|| {
                            if *offset != 0 {
                                return None;
                            }
                            env.lookup_in_namespace(gname, |k| {
                                env.constants.and_then(|c| c.get(k)).copied().or_else(|| {
                                    env.sema.and_then(|s| s.static_const_values.get(k)).copied()
                                })
                            })
                        })
                        .and_then(|value| i64::try_from(value).ok());
                }
            }
            env.constants?
                .get(name)
                .copied()
                .and_then(|value| i64::try_from(value).ok())
        }
        Expr::Unary { op, expr, .. } => match op {
            UnaryOp::Plus => int_constant(expr, env),
            UnaryOp::Neg => int_constant(expr, env)?.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}

pub(in crate::sema) fn is_null_literal(expr: &Expr) -> bool {
    match expr {
        Expr::IntLiteral(0, _) | Expr::BoolLiteral(false) => true,
        Expr::Cast { expr, .. } => is_null_literal(expr),
        _ => false,
    }
}

fn canonical_slot(place: &Place, offset: i64) -> (super::heap::ObjectId, &[PlaceStep], i64) {
    if let Some((PlaceStep::Index(idx), rest)) = place.path.split_last()
        && let Ok(base_off) = i64::try_from(*idx)
        && let Some(total) = base_off.checked_add(offset)
    {
        return (place.root, rest, total);
    }
    (place.root, place.path.as_slice(), offset)
}

fn pointers_equal(l: &ConstPointer, r: &ConstPointer) -> bool {
    match (l, r) {
        // In C++, `const T*` and `T*` to the same subobject compare equal.
        (ConstPointer::Slot(lp, lo), ConstPointer::Slot(rp, ro)) => {
            canonical_slot(lp, *lo) == canonical_slot(rp, *ro)
        }
        _ => l == r,
    }
}

fn eval_pointer_compare(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    pos: ExprPos,
    env: &ConstexprEnv<'_>,
) -> Result<Option<i128>, CompileError> {
    let raw_left = ConstPointer::from_expr(left, env);
    let raw_right = ConstPointer::from_expr(right, env);
    if raw_left.is_none() && raw_right.is_none() {
        return Ok(None);
    }
    let to_pointer = |value: Option<ConstPointer>, other: &Expr| {
        value.or_else(|| is_null_literal(other).then_some(ConstPointer::Null))
    };
    let (Some(l), Some(r)) = (to_pointer(raw_left, left), to_pointer(raw_right, right)) else {
        return Err(CompileError::new(
            "pointer comparison with a non-constant operand in constant expression",
            pos.line,
            pos.col,
        ));
    };
    use std::cmp::Ordering;
    let equality = if pointers_equal(&l, &r) {
        Ordering::Equal
    } else if matches!(l, ConstPointer::Null) || matches!(r, ConstPointer::Null) {
        Ordering::Less
    } else {
        Ordering::Greater
    };
    if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
        return Ok(Some(i128::from(if op == BinaryOp::Eq {
            equality == Ordering::Equal
        } else {
            equality != Ordering::Equal
        })));
    }
    let order = match (&l, &r) {
        (ConstPointer::Object(name, lo), ConstPointer::Object(other, ro)) if name == other => {
            lo.cmp(ro)
        }
        (ConstPointer::Slot(lp, lo), ConstPointer::Slot(rp, ro)) => {
            let (lr, lpath, lo) = canonical_slot(lp, *lo);
            let (rr, rpath, ro) = canonical_slot(rp, *ro);
            if lr != rr || lpath != rpath {
                return Err(CompileError::new(
                    "pointer ordering requires pointers into the same object",
                    pos.line,
                    pos.col,
                ));
            }
            lo.cmp(&ro)
        }
        _ => {
            return Err(CompileError::new(
                "pointer ordering requires pointers into the same object",
                pos.line,
                pos.col,
            ));
        }
    };
    let result = match op {
        BinaryOp::Lt => order == Ordering::Less,
        BinaryOp::Le => order != Ordering::Greater,
        BinaryOp::Gt => order == Ordering::Greater,
        BinaryOp::Ge => order != Ordering::Less,
        _ => unreachable!(),
    };
    Ok(Some(i128::from(result)))
}

pub(in crate::sema) fn eval_pointer_binary(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<Option<i128>, CompileError> {
    if matches!(op, BinaryOp::DotStar | BinaryOp::ArrowStar) {
        let Expr::Identifier(object) = left else {
            return Err(CompileError::new(
                "member-pointer access requires a constexpr object",
                pos.line,
                pos.col,
            ));
        };
        let Some(ConstPointer::Member(_, field)) = ConstPointer::from_expr(right, &env) else {
            return Err(CompileError::new(
                "member-pointer operand is not a constant",
                pos.line,
                pos.col,
            ));
        };
        let value = env
            .constants
            .and_then(|constants| constants.get(&format!("{}.{}", object, field)))
            .copied()
            .or_else(|| {
                env.object_fields(object)
                    .and_then(|fields| fields.get(&field))
                    .copied()
            })
            .ok_or_else(|| {
                CompileError::new(
                    "member-pointer access is not a constant expression",
                    pos.line,
                    pos.col,
                )
            })?;
        return Ok(Some(value));
    }
    if matches!(
        op,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
    ) && let Some(value) = eval_pointer_compare(op, left, right, pos, &env)?
    {
        return Ok(Some(value));
    }
    if op == BinaryOp::Sub {
        match (
            ConstPointer::from_expr(left, &env),
            ConstPointer::from_expr(right, &env),
        ) {
            (Some(ConstPointer::Object(name, lo)), Some(ConstPointer::Object(other, ro)))
                if name == other =>
            {
                return Ok(Some(i128::from(lo) - i128::from(ro)));
            }
            (Some(ConstPointer::Slot(lp, lo)), Some(ConstPointer::Slot(rp, ro))) => {
                let (lr, lpath, lo) = canonical_slot(&lp, lo);
                let (rr, rpath, ro) = canonical_slot(&rp, ro);
                if lr == rr && lpath == rpath {
                    return Ok(Some(i128::from(lo) - i128::from(ro)));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

pub(crate) const MAX_CONSTEXPR_STEPS: u64 = 1_048_576;
pub(crate) const MAX_CONSTEXPR_CALL_DEPTH: u16 = 512;

pub(in crate::sema) fn tick(env: ConstexprEnv<'_>) -> Result<(), CompileError> {
    let Some(steps) = env.steps else {
        return Ok(());
    };
    let used = steps.get() + 1;
    if used > MAX_CONSTEXPR_STEPS {
        return Err(CompileError::new(
            "constant expression evaluation limit exceeded",
            0,
            0,
        ));
    }
    steps.set(used);
    Ok(())
}

pub(in crate::sema) fn consume_step(
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<(), CompileError> {
    tick(env).map_err(|error| {
        let pos = expr.pos();
        CompileError::new(error.message, pos.line, pos.col)
    })
}

fn read_slot_int(
    heap: &ConstHeap,
    place: &Place,
    offset: i64,
    pos: ExprPos,
) -> Result<i128, CompileError> {
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    let (id, _) = heap.resolve_slot(place, offset).ok_or_else(invalid)?;
    match heap.get(id).map(|slot| &slot.value) {
        Some(ConstValue::Int(value)) => Ok(*value),
        Some(ConstValue::Array { elements, .. }) => {
            let first = *elements.first().ok_or_else(invalid)?;
            match heap.get(first).map(|s| &s.value) {
                Some(ConstValue::Int(value)) => Ok(*value),
                _ => Err(invalid()),
            }
        }
        _ => Err(invalid()),
    }
}

/// Reads the object denoted by a pointer constant. An offset must name a
/// recorded array element; dereferencing one past the end has no value.
pub(in crate::sema) fn eval_deref(
    inner: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let pos = inner.pos();
    let pointer = ConstPointer::from_expr(inner, &env)
        .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col))?;
    if let ConstPointer::Slot(place, offset) = pointer {
        let heap = env
            .heap
            .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col))?
            .borrow();
        return read_slot_int(&heap, &place, offset, pos);
    }
    let ConstPointer::Object(name, offset) = pointer else {
        return Err(CompileError::new(INVALID, pos.line, pos.col));
    };
    let key = format!("[{}]", offset);
    env.object_fields(&name)
        .and_then(|values| values.get(&key))
        .copied()
        .or_else(|| {
            if offset != 0 {
                return None;
            }
            env.constants
                .and_then(|constants| constants.get(&name))
                .or_else(|| {
                    env.sema
                        .and_then(|sema| sema.static_const_values.get(&name))
                })
                .copied()
        })
        .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col))
}

/// Reads a constexpr array element from locals first, then from global
/// objects. A `this->member[index]` access uses the current object's fields.
/// Materializes a struct prvalue (call, temporary, or nested member access)
/// into a read-only heap slot for constant member/subscript reads.
fn materialize_prvalue_place(expr: &Expr, env: ConstexprEnv<'_>) -> Option<Place> {
    let sema = env.sema?;
    let frame_cell = env.frame?;
    if let Expr::MemberAccess {
        object,
        member,
        is_arrow: false,
        ..
    } = expr
    {
        let base = resolve_place(object, env)
            .and_then(|(p, off)| (off == 0).then_some(p))
            .or_else(|| materialize_prvalue_place(object, env))?;
        return Some(base.field(member));
    }
    let id = match expr {
        Expr::TypedInitList { ty, .. } => match ty.strip_const().strip_reference() {
            Type::Struct(class) => {
                let mut frame = frame_cell.borrow().clone();
                super::statements::alloc_object_slot(
                    class,
                    Some(expr),
                    true,
                    Type::Struct(class.clone()),
                    false,
                    env,
                    &mut frame,
                )?
            }
            _ => return None,
        },
        Expr::Call { callee, args, .. } => {
            if let Expr::Identifier(name) = &**callee
                && sema.struct_layouts.contains_key(name)
            {
                let mut frame = frame_cell.borrow().clone();
                super::statements::alloc_object_slot(
                    name,
                    Some(expr),
                    true,
                    Type::Struct(name.clone()),
                    false,
                    env,
                    &mut frame,
                )?
            } else {
                super::calls::eval_constexpr_object_call(callee, args, env)?
            }
        }
        _ => return None,
    };
    Some(Place::root(id).with_const_access(true))
}

fn with_prvalue_heap<T>(
    env: ConstexprEnv<'_>,
    f: impl FnOnce(ConstexprEnv<'_>, &std::cell::RefCell<super::heap::ConstHeap>) -> Option<T>,
) -> Option<T> {
    if let Some(heap_cell) = env.heap
        && env.frame.is_some()
    {
        return f(env, heap_cell);
    }
    let heap = std::cell::RefCell::new(super::heap::ConstHeap::default());
    let frame = std::cell::RefCell::new(super::bindings::LocalFrame::default());
    let local_env = ConstexprEnv {
        heap: Some(&heap),
        frame: Some(&frame),
        ..env
    };
    f(local_env, &heap)
}

fn eval_prvalue_member_int(object: &Expr, member: &str, env: ConstexprEnv<'_>) -> Option<i128> {
    with_prvalue_heap(env, |local_env, heap_cell| {
        let base = materialize_prvalue_place(object, local_env)?;
        heap_cell.borrow().read_int(&base.field(member))
    })
}

fn eval_prvalue_subscript_int(
    array: &Expr,
    index: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Option<i128> {
    let idx = i64::try_from(eval_integral_constexpr_with_env(index, env).ok()?).ok()?;
    let Expr::MemberAccess {
        object,
        member,
        is_arrow: false,
        ..
    } = array
    else {
        return None;
    };
    with_prvalue_heap(env, |local_env, heap_cell| {
        let base = materialize_prvalue_place(object, local_env)?.field(member);
        let heap = heap_cell.borrow();
        let (place, offset) = normalize_array_index(&heap, base, idx);
        read_slot_int(&heap, &place, offset, pos).ok()
    })
}

pub(in crate::sema) fn eval_array_subscript(
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let invalid_at = || {
        let pos = expr.pos();
        CompileError::new(INVALID, pos.line, pos.col)
    };
    let Expr::ArraySubscript { array, index, .. } = expr else {
        return Err(invalid_at());
    };
    if let Some(heap_cell) = env.heap
        && env.frame.is_some()
        && let Some((place, offset)) = resolve_place(expr, env)
    {
        return read_slot_int(&heap_cell.borrow(), &place, offset, expr.pos());
    }
    let index_val = eval_integral_constexpr_with_env(index, env)?;
    if let Some((local_key, static_object, static_key)) =
        array_subscript_keys(array, index_val, "this.")
        && let Some(value) = env
            .constants
            .and_then(|constants| constants.get(&local_key))
            .copied()
            .or_else(|| {
                env.object_fields(static_object)
                    .and_then(|values| values.get(&static_key))
                    .copied()
            })
    {
        return Ok(value);
    }
    eval_prvalue_subscript_int(array, index, expr.pos(), env).ok_or_else(invalid_at)
}

pub(in crate::sema) fn array_subscript_keys<'a>(
    array: &'a Expr,
    index: i128,
    this_prefix: &str,
) -> Option<(String, &'a str, String)> {
    match array {
        Expr::Identifier(name) => Some((format!("{name}[{index}]"), name, format!("[{index}]"))),
        Expr::MemberAccess { object, member, .. } => {
            let key = format!("{member}[{index}]");
            match &**object {
                Expr::This => {
                    let key = format!("{this_prefix}{key}");
                    Some((key.clone(), "", key))
                }
                Expr::Identifier(name) => Some((format!("{name}.{key}"), name, key)),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(in crate::sema) fn eval_member_constexpr(
    object: &Expr,
    member: &str,
    is_arrow: bool,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if let Some(heap_cell) = env.heap
        && env.frame.is_some()
    {
        let base = if is_arrow {
            match ConstPointer::from_expr(object, &env) {
                Some(ConstPointer::Slot(base, 0)) => Some(base),
                _ => None,
            }
        } else {
            match resolve_place(object, env) {
                Some((base, 0)) => Some(base),
                _ => None,
            }
        };
        if let Some(base) = base
            && let Some(v) = heap_cell.borrow().read_int(&base.field(member))
        {
            return Ok(v);
        }
    }
    if !is_arrow && let Some(v) = eval_prvalue_member_int(object, member, env) {
        return Ok(v);
    }
    if !is_arrow && let Expr::Identifier(name) = object {
        if let Some(value) = env
            .constants
            .and_then(|constants| constants.get(&format!("{name}.{member}")))
            .copied()
            .or_else(|| {
                env.object_fields(name)
                    .and_then(|fields| fields.get(member))
                    .copied()
            })
        {
            return Ok(value);
        }
        if let Some(id) = env.slot_object_id(name)
            && let Some(heap_cell) = env.heap
            && let Some(ConstPointer::Object(gname, 0)) =
                heap_cell.borrow().get(id).and_then(|s| match &s.value {
                    ConstValue::Pointer(p) => Some(p.clone()),
                    _ => None,
                })
            && let Some(value) = env
                .object_fields(&gname)
                .and_then(|fields| fields.get(member))
                .copied()
        {
            return Ok(value);
        }
    }
    if !is_arrow
        && let Expr::MemberAccess {
            object: inner_object,
            member: inner_member,
            is_arrow: false,
            ..
        } = object
        && let Expr::Identifier(name) = &**inner_object
        && let Some(value) = env
            .object_fields(name)
            .and_then(|fields| fields.get(&format!("{}.{}", inner_member, member)))
    {
        return Ok(*value);
    }
    env.sema
        .and_then(|sema| sema.resolve_static_member_constexpr(object, member, pos))
        .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col))
}

impl<'a> ConstexprEnv<'a> {
    /// Looks up a static object's fields, preferring the enclosing namespace.
    pub(crate) fn object_fields(
        &self,
        name: &str,
    ) -> Option<&'a crate::collections::HashMap<String, i128>> {
        self.lookup_in_namespace(name, |key| self.sema?.static_object_values.get(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sema::constexpr::bindings::LocalFrame;
    use crate::sema::constexpr::heap::{ConstHeap, ConstValue, Place};
    use std::cell::RefCell;

    fn pos() -> ExprPos {
        ExprPos { line: 1, col: 1 }
    }

    fn ident(name: &str) -> Expr {
        Expr::Identifier(name.to_string())
    }

    fn add_expr(left: Expr, right: i128) -> Expr {
        Expr::Binary {
            op: BinaryOp::Add,
            left: Box::new(left),
            right: Box::new(Expr::IntLiteral(right, Type::Int)),
            pos: pos(),
        }
    }

    fn addr_of(inner: Expr) -> Expr {
        Expr::Unary {
            op: UnaryOp::AddrOf,
            expr: Box::new(inner),
            pos: pos(),
        }
    }

    fn subscript(array: &str, index: i128) -> Expr {
        Expr::ArraySubscript {
            array: Box::new(ident(array)),
            index: Box::new(Expr::IntLiteral(index, Type::Int)),
            pos: pos(),
        }
    }

    fn make_array(
        heap: &mut ConstHeap,
        vals: &[i128],
    ) -> Result<super::super::heap::ObjectId, &'static str> {
        let mut elements = Vec::with_capacity(vals.len());
        for &val in vals {
            elements.push(
                heap.alloc(Type::Int, false, ConstValue::Int(val))
                    .ok_or("alloc element failed")?,
            );
        }
        heap.alloc(
            Type::Array(Box::new(Type::Int), vals.len()),
            false,
            ConstValue::Array {
                elem_ty: Type::Int,
                elements,
            },
        )
        .ok_or("alloc array failed")
    }

    #[test]
    fn slot_pointer_equality_ordering_and_subtraction() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let mut frame = LocalFrame::default();
        let arr = make_array(&mut heap, &[10, 20, 30, 40])?;
        let a = heap
            .alloc(Type::Int, false, ConstValue::Int(1))
            .ok_or("alloc a failed")?;
        let b = heap
            .alloc(Type::Int, false, ConstValue::Int(2))
            .ok_or("alloc b failed")?;
        frame.scopes.bind("arr", arr);
        frame.scopes.bind("a", a);
        frame.scopes.bind("b", b);

        let heap_cell = RefCell::new(heap);
        let frame_cell = RefCell::new(frame);
        let env = ConstexprEnv {
            heap: Some(&heap_cell),
            frame: Some(&frame_cell),
            ..Default::default()
        };

        assert_eq!(
            ConstPointer::Slot(Place::root(arr), 1).offset(2),
            Some(ConstPointer::Slot(Place::root(arr), 3))
        );

        let arr_plus_4 = add_expr(ident("arr"), 4);
        let elem0_plus_4 = add_expr(addr_of(subscript("arr", 0)), 4);
        assert_eq!(
            eval_pointer_compare(BinaryOp::Eq, &arr_plus_4, &elem0_plus_4, pos(), &env)
                .map_err(|_| "eq failed")?,
            Some(1)
        );
        assert_eq!(
            eval_pointer_compare(
                BinaryOp::Lt,
                &add_expr(ident("arr"), 1),
                &add_expr(ident("arr"), 3),
                pos(),
                &env,
            )
            .map_err(|_| "lt failed")?,
            Some(1)
        );
        assert_eq!(
            eval_pointer_binary(
                BinaryOp::Sub,
                &addr_of(subscript("arr", 3)),
                &addr_of(subscript("arr", 1)),
                pos(),
                env,
            )
            .map_err(|_| "sub failed")?,
            Some(2)
        );
        assert_eq!(
            eval_pointer_compare(
                BinaryOp::Ne,
                &addr_of(ident("a")),
                &addr_of(ident("b")),
                pos(),
                &env
            )
            .map_err(|_| "ne a b failed")?,
            Some(1)
        );
        assert_eq!(
            eval_pointer_compare(
                BinaryOp::Ne,
                &addr_of(ident("a")),
                &Expr::IntLiteral(0, Type::Int),
                pos(),
                &env,
            )
            .map_err(|_| "ne null failed")?,
            Some(1)
        );
        Ok(())
    }

    #[test]
    fn slot_pointer_deref_oob_fails() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let mut frame = LocalFrame::default();
        let arr = make_array(&mut heap, &[10, 20, 30])?;
        frame.scopes.bind("arr", arr);
        let heap_cell = RefCell::new(heap);
        let frame_cell = RefCell::new(frame);
        let env = ConstexprEnv {
            heap: Some(&heap_cell),
            frame: Some(&frame_cell),
            ..Default::default()
        };

        assert!(eval_deref(&add_expr(ident("arr"), 3), env).is_err());
        assert_eq!(
            eval_deref(&add_expr(ident("arr"), 2), env).map_err(|_| "deref 2 failed")?,
            30
        );
        assert_eq!(
            eval_deref(&ident("arr"), env).map_err(|_| "deref 0 failed")?,
            10
        );
        Ok(())
    }

    #[test]
    fn slot_pointer_ordering_across_distinct_objects_fails() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let mut frame = LocalFrame::default();
        let a = heap
            .alloc(Type::Int, false, ConstValue::Int(1))
            .ok_or("alloc a failed")?;
        let b = heap
            .alloc(Type::Int, false, ConstValue::Int(2))
            .ok_or("alloc b failed")?;
        frame.scopes.bind("a", a);
        frame.scopes.bind("b", b);
        let heap_cell = RefCell::new(heap);
        let frame_cell = RefCell::new(frame);
        let env = ConstexprEnv {
            heap: Some(&heap_cell),
            frame: Some(&frame_cell),
            ..Default::default()
        };

        assert!(
            eval_pointer_compare(
                BinaryOp::Lt,
                &addr_of(ident("a")),
                &addr_of(ident("b")),
                pos(),
                &env
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn eval_array_subscript_reads_index_zero() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let mut frame = LocalFrame::default();
        let arr = make_array(&mut heap, &[10, 20, 30])?;
        frame.scopes.bind("arr", arr);
        let heap_cell = RefCell::new(heap);
        let frame_cell = RefCell::new(frame);
        let env = ConstexprEnv {
            heap: Some(&heap_cell),
            frame: Some(&frame_cell),
            ..Default::default()
        };

        assert_eq!(
            eval_array_subscript(&subscript("arr", 0), env).map_err(|_| "arr[0] failed")?,
            10
        );
        assert_eq!(
            eval_array_subscript(&subscript("arr", 2), env).map_err(|_| "arr[2] failed")?,
            30
        );
        Ok(())
    }

    #[test]
    fn addressof_const_ref_preserves_const_access() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let mut frame = LocalFrame::default();
        let x = heap
            .alloc(Type::Int, false, ConstValue::Int(5))
            .ok_or("alloc x failed")?;
        let cr = heap
            .alloc(
                Type::Reference(Box::new(Type::Const(Box::new(Type::Int)))),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc cr failed")?;
        frame.scopes.bind("x", x);
        frame.scopes.bind("cr", cr);
        let heap_cell = RefCell::new(heap);
        let frame_cell = RefCell::new(frame);
        let env = ConstexprEnv {
            heap: Some(&heap_cell),
            frame: Some(&frame_cell),
            ..Default::default()
        };

        let Some(ConstPointer::Slot(place, 0)) = ConstPointer::addressof(&ident("cr"), &env) else {
            return Err("expected Slot pointer");
        };
        assert!(place.const_access);
        assert!(!heap_cell.borrow_mut().write_int(&place, 99));
        assert_eq!(heap_cell.borrow().read_int(&Place::root(x)), Some(5));
        Ok(())
    }
}
