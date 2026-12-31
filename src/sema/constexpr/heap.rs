//! Object-ID arena for constexpr evaluation.
//!
//! Each local variable, struct field, and array element occupies its own
//! `ObjectSlot` identified by a monotonic `ObjectId`, so shadowing,
//! pointers, references, and mutable members share identity directly instead
//! of relying on flat string keys or synthetic prefixes.

use super::values::ConstPointer;
use crate::ast::types::Type;
use crate::collections::HashMap;

/// Unique identity of a single allocated constexpr object, field, or element.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ObjectId(pub u32);

/// One step along a field or array-element access path from an `ObjectId`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceStep {
    Field(String),
    Index(usize),
}

/// Stable address of a constexpr object or subobject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub root: ObjectId,
    pub path: Vec<PlaceStep>,
    pub const_access: bool,
}

impl Place {
    pub(crate) fn root(id: ObjectId) -> Self {
        Self {
            root: id,
            path: Vec::new(),
            const_access: false,
        }
    }

    pub(crate) fn with_const_access(mut self, const_access: bool) -> Self {
        self.const_access = const_access;
        self
    }

    pub(crate) fn field(&self, name: impl Into<String>) -> Self {
        let mut path = self.path.clone();
        path.push(PlaceStep::Field(name.into()));
        Self {
            root: self.root,
            path,
            const_access: self.const_access,
        }
    }

    pub(crate) fn index(&self, idx: usize) -> Self {
        let mut path = self.path.clone();
        path.push(PlaceStep::Index(idx));
        Self {
            root: self.root,
            path,
            const_access: self.const_access,
        }
    }
}

/// Value stored inside one constexpr `ObjectSlot`.
#[derive(Clone, Debug)]
pub(crate) enum ConstValue {
    Int(i128),
    Float(f64),
    Pointer(ConstPointer),
    Ref(Place),
    Struct {
        class: String,
        fields: HashMap<String, ObjectId>,
    },
    Array {
        elements: Vec<ObjectId>,
    },
    Uninitialized,
}

/// Storage metadata and value for one constexpr object.
#[derive(Clone, Debug)]
pub(crate) struct ObjectSlot {
    pub ty: Type,
    pub is_mutable_member: bool,
    pub value: ConstValue,
}

/// Arena of constexpr objects allocated during evaluation.
#[derive(Clone, Debug, Default)]
pub(crate) struct ConstHeap {
    slots: Vec<ObjectSlot>,
}

impl ConstHeap {
    /// Allocates a new object slot and returns its unique `ObjectId`.
    /// Returns `None` if the arena index would overflow `u32`.
    pub(crate) fn alloc(
        &mut self,
        ty: Type,
        is_mutable_member: bool,
        value: ConstValue,
    ) -> Option<ObjectId> {
        let index = u32::try_from(self.slots.len()).ok()?;
        self.slots.push(ObjectSlot {
            ty,
            is_mutable_member,
            value,
        });
        Some(ObjectId(index))
    }

    pub(crate) fn get(&self, id: ObjectId) -> Option<&ObjectSlot> {
        self.slots.get(id.0 as usize)
    }

    pub(crate) fn get_mut(&mut self, id: ObjectId) -> Option<&mut ObjectSlot> {
        self.slots.get_mut(id.0 as usize)
    }

    /// Resolves `place` to its target `ObjectId` and reports whether the
    /// resolved access path is `const`. Follows reference slots transparently
    /// and resets enclosing `const` when crossing a reference member.
    pub(crate) fn resolve(&self, place: &Place) -> Option<(ObjectId, bool)> {
        self.resolve_with_budget(place, self.slots.len())
    }

    fn resolve_with_budget(&self, place: &Place, remaining: usize) -> Option<(ObjectId, bool)> {
        if remaining == 0 {
            return None;
        }
        let mut current_id = place.root;
        let mut current = self.get(current_id)?;
        let mut is_const = current.ty.is_const() || place.const_access;
        if let ConstValue::Ref(target) = &current.value {
            return self.resolve_with_budget(
                &Place {
                    root: target.root,
                    path: target
                        .path
                        .iter()
                        .chain(place.path.iter())
                        .cloned()
                        .collect(),
                    const_access: target.const_access
                        || place.const_access
                        || current.ty.strip_reference().is_const(),
                },
                remaining - 1,
            );
        }
        for step in &place.path {
            match (step, &current.value) {
                (PlaceStep::Field(name), ConstValue::Struct { fields, .. }) => {
                    let field_id = *fields.get(name)?;
                    let field = self.get(field_id)?;
                    if let ConstValue::Ref(target) = &field.value {
                        let (resolved_id, target_const) =
                            self.resolve_with_budget(target, remaining - 1)?;
                        current_id = resolved_id;
                        current = self.get(current_id)?;
                        is_const = target_const || field.ty.strip_reference().is_const();
                    } else {
                        current_id = field_id;
                        current = field;
                        is_const =
                            (is_const && !current.is_mutable_member) || current.ty.is_const();
                    }
                }
                (PlaceStep::Index(idx), ConstValue::Array { elements, .. }) => {
                    let elem_id = *elements.get(*idx)?;
                    let elem = self.get(elem_id)?;
                    current_id = elem_id;
                    current = elem;
                    is_const = is_const || current.ty.is_const();
                }
                _ => return None,
            }
        }
        Some((current_id, is_const))
    }

    /// Follows leading `ConstValue::Ref` slots to the underlying target `Place`.
    pub(crate) fn unwrap_ref(&self, place: &Place) -> Option<Place> {
        let mut current = place.clone();
        let mut remaining = self.slots.len();
        while remaining > 0 {
            let slot = self.get(current.root)?;
            let ConstValue::Ref(target) = &slot.value else {
                return Some(current);
            };
            let is_const = current.const_access
                || target.const_access
                || slot.ty.is_const()
                || slot.ty.strip_reference().is_const();
            let mut path = target.path.clone();
            path.extend(current.path);
            current = Place {
                root: target.root,
                path,
                const_access: is_const,
            };
            remaining -= 1;
        }
        None
    }

    /// Resolves `place` shifted by a signed element `offset`.
    pub(crate) fn resolve_slot(&self, place: &Place, offset: i64) -> Option<(ObjectId, bool)> {
        let root_slot = self.get(place.root)?;
        if matches!(root_slot.value, ConstValue::Ref(_)) {
            let unwrapped = self.unwrap_ref(place)?;
            return self.resolve_slot(&unwrapped, offset);
        }
        if offset == 0 {
            return self.resolve(place);
        }
        if let Some(PlaceStep::Index(base_idx)) = place.path.last() {
            let new_idx = i64::try_from(*base_idx).ok()?.checked_add(offset)?;
            if new_idx < 0 {
                return None;
            }
            let new_idx = usize::try_from(new_idx).ok()?;
            let mut path = place.path[..place.path.len() - 1].to_vec();
            path.push(PlaceStep::Index(new_idx));
            return self.resolve(&Place {
                root: place.root,
                path,
                const_access: place.const_access,
            });
        }
        let (id, is_const) = self.resolve(place)?;
        let slot = self.get(id)?;
        if let ConstValue::Array { elements, .. } = &slot.value {
            if offset < 0 {
                return None;
            }
            let idx = usize::try_from(offset).ok()?;
            let elem_id = *elements.get(idx)?;
            let elem = self.get(elem_id)?;
            return Some((elem_id, is_const || elem.ty.is_const()));
        }
        None
    }

    pub(crate) fn read_int(&self, place: &Place) -> Option<i128> {
        let (id, _) = self.resolve(place)?;
        match self.get(id)?.value {
            ConstValue::Int(value) => Some(value),
            _ => None,
        }
    }

    fn write_value(&mut self, place: &Place, value: ConstValue) -> bool {
        let Some((id, is_const)) = self.resolve(place) else {
            return false;
        };
        if is_const {
            return false;
        }
        let Some(slot) = self.get_mut(id) else {
            return false;
        };
        slot.value = value;
        true
    }

    /// Writes an integer value to `place` if it resolves to a mutable slot.
    /// Returns `false` if `place` is invalid or `const`-qualified.
    pub(crate) fn write_int(&mut self, place: &Place, value: i128) -> bool {
        self.write_value(place, ConstValue::Int(value))
    }

    pub(crate) fn read_float(&self, place: &Place) -> Option<f64> {
        let (id, _) = self.resolve(place)?;
        match self.get(id)?.value {
            ConstValue::Float(value) => Some(value),
            _ => None,
        }
    }

    /// Writes a floating-point value to `place` if it resolves to a mutable slot.
    /// Returns `false` if `place` is invalid or `const`-qualified.
    pub(crate) fn write_float(&mut self, place: &Place, value: f64) -> bool {
        self.write_value(place, ConstValue::Float(value))
    }

    #[cfg(test)]
    pub(crate) fn read_pointer(&self, place: &Place) -> Option<ConstPointer> {
        let (id, _) = self.resolve(place)?;
        match &self.get(id)?.value {
            ConstValue::Pointer(target) => Some(target.clone()),
            _ => None,
        }
    }

    /// Writes a pointer value to `place` if it resolves to a mutable slot.
    /// Returns `false` if `place` is invalid or `const`-qualified.
    pub(crate) fn write_pointer(&mut self, place: &Place, value: ConstPointer) -> bool {
        self.write_value(place, ConstValue::Pointer(value))
    }

    /// Deep-copies `src` (struct fields and array elements) into newly allocated
    /// slots up to `max_slots` total arena entries. Reference slots keep pointing
    /// to their original targets.
    pub(crate) fn clone_object(&mut self, src: ObjectId, max_slots: usize) -> Option<ObjectId> {
        if self.slots.len() >= max_slots {
            return None;
        }
        let slot = self.get(src)?.clone();
        let dst = self.alloc(slot.ty, slot.is_mutable_member, ConstValue::Uninitialized)?;
        let cloned_value = match slot.value {
            ConstValue::Struct { class, fields } => {
                let mut new_fields = HashMap::default();
                for (name, field_id) in fields {
                    let new_field_id = self.clone_object(field_id, max_slots)?;
                    new_fields.insert(name, new_field_id);
                }
                ConstValue::Struct {
                    class,
                    fields: new_fields,
                }
            }
            ConstValue::Array { elements } => {
                let mut new_elements = Vec::with_capacity(elements.len());
                for elem_id in elements {
                    let new_elem_id = self.clone_object(elem_id, max_slots)?;
                    new_elements.push(new_elem_id);
                }
                ConstValue::Array {
                    elements: new_elements,
                }
            }
            other => other,
        };
        self.get_mut(dst)?.value = cloned_value;
        Some(dst)
    }

    /// Flattens an aggregate object's integer and floating-point leaf values into
    /// dotted field and bracketed index keys.
    pub(crate) fn flatten_object(
        &self,
        id: ObjectId,
    ) -> (HashMap<String, i128>, HashMap<String, f64>) {
        let mut ints = HashMap::default();
        let mut floats = HashMap::default();
        self.flatten_into(id, "", &mut ints, &mut floats);
        (ints, floats)
    }

    fn flatten_into(
        &self,
        id: ObjectId,
        prefix: &str,
        ints: &mut HashMap<String, i128>,
        floats: &mut HashMap<String, f64>,
    ) {
        let Some(slot) = self.get(id) else {
            return;
        };
        match &slot.value {
            ConstValue::Int(value) => {
                if !prefix.is_empty() {
                    ints.insert(prefix.to_string(), *value);
                }
            }
            ConstValue::Float(value) => {
                if !prefix.is_empty() {
                    floats.insert(prefix.to_string(), *value);
                }
            }
            ConstValue::Struct { fields, .. } => {
                for (name, field_id) in fields {
                    let key = if prefix.is_empty() {
                        name.clone()
                    } else {
                        format!("{prefix}.{name}")
                    };
                    self.flatten_into(*field_id, &key, ints, floats);
                }
            }
            ConstValue::Array { elements, .. } => {
                for (idx, elem_id) in elements.iter().enumerate() {
                    let key = format!("{prefix}[{idx}]");
                    self.flatten_into(*elem_id, &key, ints, floats);
                }
            }
            ConstValue::Pointer(_) | ConstValue::Ref(_) | ConstValue::Uninitialized => {}
        }
    }
}

/// Lexical scope stack mapping identifiers to `ObjectId`s.
#[derive(Clone, Debug, Default)]
pub(crate) struct ScopeStack {
    scopes: Vec<HashMap<String, ObjectId>>,
}

impl ScopeStack {
    pub(crate) fn push_scope(&mut self) {
        self.scopes.push(HashMap::default());
    }

    pub(crate) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(crate) fn bind(&mut self, name: impl Into<String>, id: ObjectId) {
        if self.scopes.is_empty() {
            self.push_scope();
        }
        if let Some(top) = self.scopes.last_mut() {
            top.insert(name.into(), id);
        }
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<ObjectId> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadowing_preserves_outer_reference_target() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let mut scopes = ScopeStack::default();

        let outer_x = heap
            .alloc(Type::Int, false, ConstValue::Int(5))
            .ok_or("alloc failed")?;
        let inner_x = heap
            .alloc(Type::Int, false, ConstValue::Int(99))
            .ok_or("alloc failed")?;
        scopes.bind("x", outer_x);
        let r = heap
            .alloc(
                Type::Reference(Box::new(Type::Int)),
                false,
                ConstValue::Ref(Place::root(outer_x)),
            )
            .ok_or("alloc failed")?;
        scopes.bind("r", r);

        scopes.push_scope();
        scopes.bind("x", inner_x);

        assert!(heap.write_int(&Place::root(r), 10));
        assert_eq!(heap.read_int(&Place::root(outer_x)), Some(10));
        assert_eq!(heap.read_int(&Place::root(inner_x)), Some(99));
        assert_eq!(scopes.lookup("x"), Some(inner_x));

        scopes.pop_scope();
        assert_eq!(scopes.lookup("x"), Some(outer_x));
        Ok(())
    }

    #[test]
    fn const_struct_mutable_member_and_ref_member_constness() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let target = heap
            .alloc(Type::Int, false, ConstValue::Int(0))
            .ok_or("alloc failed")?;
        let mut_field = heap
            .alloc(Type::Int, true, ConstValue::Int(1))
            .ok_or("alloc failed")?;
        let plain_field = heap
            .alloc(Type::Int, false, ConstValue::Int(2))
            .ok_or("alloc failed")?;
        let ref_field = heap
            .alloc(
                Type::Reference(Box::new(Type::Int)),
                false,
                ConstValue::Ref(Place::root(target)),
            )
            .ok_or("alloc failed")?;

        let mut fields = HashMap::default();
        fields.insert("m".to_string(), mut_field);
        fields.insert("c".to_string(), plain_field);
        fields.insert("r".to_string(), ref_field);

        let obj = heap
            .alloc(
                Type::Const(Box::new(Type::Struct("S".to_string()))),
                false,
                ConstValue::Struct {
                    class: "S".to_string(),
                    fields,
                },
            )
            .ok_or("alloc failed")?;
        let base = Place::root(obj);

        assert!(heap.write_int(&base.field("m"), 33));
        assert_eq!(heap.read_int(&base.field("m")), Some(33));

        assert!(!heap.write_int(&base.field("c"), 99));
        assert_eq!(heap.read_int(&base.field("c")), Some(2));

        assert!(heap.write_int(&base.field("r"), 42));
        assert_eq!(heap.read_int(&Place::root(target)), Some(42));
        Ok(())
    }

    #[test]
    fn pointer_and_const_ref_parameters_alias_same_slot() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let x = heap
            .alloc(Type::Int, false, ConstValue::Int(1))
            .ok_or("alloc failed")?;
        let mut fields = HashMap::default();
        fields.insert("x".to_string(), x);
        let s = heap
            .alloc(
                Type::Struct("Pair".to_string()),
                false,
                ConstValue::Struct {
                    class: "Pair".to_string(),
                    fields,
                },
            )
            .ok_or("alloc failed")?;
        let ptr = heap
            .alloc(
                Type::Pointer(Box::new(Type::Struct("Pair".to_string()))),
                false,
                ConstValue::Pointer(ConstPointer::Slot(Place::root(s), 0)),
            )
            .ok_or("alloc failed")?;
        let const_ref = heap
            .alloc(
                Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
                    "Pair".to_string(),
                ))))),
                false,
                ConstValue::Ref(Place::root(s)),
            )
            .ok_or("alloc failed")?;

        let ConstPointer::Slot(target, 0) = heap
            .read_pointer(&Place::root(ptr))
            .ok_or("read_pointer failed")?
        else {
            return Err("expected Slot pointer");
        };
        assert!(heap.write_int(&target.field("x"), 42));
        assert_eq!(heap.read_int(&Place::root(const_ref).field("x")), Some(42));
        Ok(())
    }

    #[test]
    fn uninitialized_slot_rejects_read_and_accepts_write() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let slot = heap
            .alloc(Type::Int, false, ConstValue::Uninitialized)
            .ok_or("alloc failed")?;
        assert_eq!(heap.read_int(&Place::root(slot)), None);
        assert!(heap.write_int(&Place::root(slot), 7));
        assert_eq!(heap.read_int(&Place::root(slot)), Some(7));
        Ok(())
    }

    #[test]
    fn const_outer_pointer_member_does_not_freeze_pointee() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let x = heap
            .alloc(Type::Int, false, ConstValue::Int(0))
            .ok_or("alloc failed")?;
        let p_field = heap
            .alloc(
                Type::Pointer(Box::new(Type::Int)),
                false,
                ConstValue::Pointer(ConstPointer::Slot(Place::root(x), 0)),
            )
            .ok_or("alloc failed")?;
        let mut fields = HashMap::default();
        fields.insert("p".to_string(), p_field);
        let outer = heap
            .alloc(
                Type::Const(Box::new(Type::Struct("Outer".to_string()))),
                false,
                ConstValue::Struct {
                    class: "Outer".to_string(),
                    fields,
                },
            )
            .ok_or("alloc failed")?;
        let ConstPointer::Slot(pointee, 0) = heap
            .read_pointer(&Place::root(outer).field("p"))
            .ok_or("read_pointer failed")?
        else {
            return Err("expected Slot pointer");
        };
        assert!(heap.write_int(&pointee, 42));
        assert_eq!(heap.read_int(&Place::root(x)), Some(42));
        Ok(())
    }

    #[test]
    fn const_access_view_blocks_write_without_mutating_underlying_slot() -> Result<(), &'static str>
    {
        let mut heap = ConstHeap::default();
        let x = heap
            .alloc(Type::Int, false, ConstValue::Int(1))
            .ok_or("alloc failed")?;
        let mut fields = HashMap::default();
        fields.insert("x".to_string(), x);
        let s = heap
            .alloc(
                Type::Struct("Pair".to_string()),
                false,
                ConstValue::Struct {
                    class: "Pair".to_string(),
                    fields,
                },
            )
            .ok_or("alloc failed")?;

        let const_view = Place::root(s).with_const_access(true);
        let mut_view = Place::root(s);

        assert!(!heap.write_int(&const_view.field("x"), 9));
        assert!(heap.write_int(&mut_view.field("x"), 42));
        assert_eq!(heap.read_int(&const_view.field("x")), Some(42));
        Ok(())
    }

    #[test]
    fn const_access_resets_for_mutable_member_and_ref_member() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let target = heap
            .alloc(Type::Int, false, ConstValue::Int(0))
            .ok_or("alloc failed")?;
        let m = heap
            .alloc(Type::Int, true, ConstValue::Int(1))
            .ok_or("alloc failed")?;
        let c = heap
            .alloc(Type::Int, false, ConstValue::Int(2))
            .ok_or("alloc failed")?;
        let r = heap
            .alloc(
                Type::Reference(Box::new(Type::Int)),
                false,
                ConstValue::Ref(Place::root(target)),
            )
            .ok_or("alloc failed")?;
        let mut fields = HashMap::default();
        fields.insert("m".to_string(), m);
        fields.insert("c".to_string(), c);
        fields.insert("r".to_string(), r);
        let s = heap
            .alloc(
                Type::Struct("S".to_string()),
                false,
                ConstValue::Struct {
                    class: "S".to_string(),
                    fields,
                },
            )
            .ok_or("alloc failed")?;

        let const_view = Place::root(s).with_const_access(true);
        assert!(heap.write_int(&const_view.field("m"), 11));
        assert!(heap.write_int(&const_view.field("r"), 22));
        assert!(!heap.write_int(&const_view.field("c"), 33));
        assert_eq!(heap.read_int(&const_view.field("m")), Some(11));
        assert_eq!(heap.read_int(&Place::root(target)), Some(22));
        assert_eq!(heap.read_int(&const_view.field("c")), Some(2));
        Ok(())
    }

    #[test]
    fn resolve_slot_handles_array_offsets_and_rejects_oob() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let e0 = heap
            .alloc(Type::Int, false, ConstValue::Int(10))
            .ok_or("alloc failed")?;
        let e1 = heap
            .alloc(Type::Int, false, ConstValue::Int(20))
            .ok_or("alloc failed")?;
        let e2 = heap
            .alloc(Type::Int, false, ConstValue::Int(30))
            .ok_or("alloc failed")?;
        let a = heap
            .alloc(
                Type::Array(Box::new(Type::Int), 3),
                false,
                ConstValue::Array {
                    elements: vec![e0, e1, e2],
                },
            )
            .ok_or("alloc failed")?;

        let (id_pos, _) = heap
            .resolve_slot(&Place::root(a), 1)
            .ok_or("offset 1 failed")?;
        assert_eq!(heap.read_int(&Place::root(id_pos)), Some(20));

        let (id_neg, _) = heap
            .resolve_slot(&Place::root(a).index(2), -1)
            .ok_or("offset -1 from index 2 failed")?;
        assert_eq!(heap.read_int(&Place::root(id_neg)), Some(20));

        assert_eq!(heap.resolve_slot(&Place::root(a), 3), None);
        assert_eq!(heap.resolve_slot(&Place::root(a), -1), None);
        Ok(())
    }

    #[test]
    fn clone_object_copies_values_and_preserves_ref_targets() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let x = heap
            .alloc(Type::Int, false, ConstValue::Int(0))
            .ok_or("alloc failed")?;
        let v = heap
            .alloc(Type::Int, false, ConstValue::Int(1))
            .ok_or("alloc failed")?;
        let r = heap
            .alloc(
                Type::Reference(Box::new(Type::Int)),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc failed")?;
        let mut fields = HashMap::default();
        fields.insert("v".to_string(), v);
        fields.insert("r".to_string(), r);
        let r_id = heap
            .alloc(
                Type::Struct("R".to_string()),
                false,
                ConstValue::Struct {
                    class: "R".to_string(),
                    fields,
                },
            )
            .ok_or("alloc failed")?;

        let cloned = heap.clone_object(r_id, 1024).ok_or("clone_object failed")?;
        assert!(heap.write_int(&Place::root(cloned).field("v"), 9));
        assert!(heap.write_int(&Place::root(cloned).field("r"), 42));
        assert_eq!(heap.read_int(&Place::root(r_id).field("v")), Some(1));
        assert_eq!(heap.read_int(&Place::root(cloned).field("v")), Some(9));
        assert_eq!(heap.read_int(&Place::root(x)), Some(42));
        Ok(())
    }

    #[test]
    fn flatten_object_emits_nested_and_array_keys() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let i = heap
            .alloc(Type::Int, false, ConstValue::Int(3))
            .ok_or("alloc failed")?;
        let d = heap
            .alloc(Type::Double, false, ConstValue::Float(1.5))
            .ok_or("alloc failed")?;
        let y = heap
            .alloc(Type::Int, false, ConstValue::Int(4))
            .ok_or("alloc failed")?;
        let mut inner_fields = HashMap::default();
        inner_fields.insert("y".to_string(), y);
        let inner = heap
            .alloc(
                Type::Struct("Inner".to_string()),
                false,
                ConstValue::Struct {
                    class: "Inner".to_string(),
                    fields: inner_fields,
                },
            )
            .ok_or("alloc failed")?;
        let a0 = heap
            .alloc(Type::Int, false, ConstValue::Int(7))
            .ok_or("alloc failed")?;
        let a1 = heap
            .alloc(Type::Int, false, ConstValue::Int(8))
            .ok_or("alloc failed")?;
        let a = heap
            .alloc(
                Type::Array(Box::new(Type::Int), 2),
                false,
                ConstValue::Array {
                    elements: vec![a0, a1],
                },
            )
            .ok_or("alloc failed")?;
        let mut fields = HashMap::default();
        fields.insert("i".to_string(), i);
        fields.insert("d".to_string(), d);
        fields.insert("in".to_string(), inner);
        fields.insert("a".to_string(), a);
        let s = heap
            .alloc(
                Type::Struct("S".to_string()),
                false,
                ConstValue::Struct {
                    class: "S".to_string(),
                    fields,
                },
            )
            .ok_or("alloc failed")?;

        let (ints, floats) = heap.flatten_object(s);
        assert_eq!(ints.get("i"), Some(&3));
        assert_eq!(ints.get("in.y"), Some(&4));
        assert_eq!(ints.get("a[0]"), Some(&7));
        assert_eq!(ints.get("a[1]"), Some(&8));
        assert_eq!(floats.get("d"), Some(&1.5));
        Ok(())
    }

    #[test]
    fn unwrap_ref_preserves_const_access_and_const_ref_type() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let x = heap
            .alloc(Type::Int, false, ConstValue::Int(1))
            .ok_or("alloc x failed")?;
        let r = heap
            .alloc(
                Type::Reference(Box::new(Type::Int)),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc r failed")?;
        let cr = heap
            .alloc(
                Type::Reference(Box::new(Type::Const(Box::new(Type::Int)))),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc cr failed")?;
        let tcr = heap
            .alloc(
                Type::Const(Box::new(Type::Reference(Box::new(Type::Int)))),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc tcr failed")?;

        let const_view = heap
            .unwrap_ref(&Place::root(r).with_const_access(true))
            .ok_or("unwrap const view failed")?;
        assert!(const_view.const_access);
        assert!(!heap.write_int(&const_view, 9));

        let unwrapped_cr = heap
            .unwrap_ref(&Place::root(cr))
            .ok_or("unwrap const int& failed")?;
        assert!(unwrapped_cr.const_access);
        assert!(!heap.write_int(&unwrapped_cr, 10));

        let unwrapped_tcr = heap
            .unwrap_ref(&Place::root(tcr))
            .ok_or("unwrap const(ref) failed")?;
        assert!(unwrapped_tcr.const_access);
        assert!(!heap.write_int(&unwrapped_tcr, 11));

        assert_eq!(heap.read_int(&Place::root(x)), Some(1));

        let unwrapped_r = heap
            .unwrap_ref(&Place::root(r))
            .ok_or("unwrap mutable ref failed")?;
        assert!(!unwrapped_r.const_access);
        assert!(heap.write_int(&unwrapped_r, 42));
        assert_eq!(heap.read_int(&Place::root(x)), Some(42));
        Ok(())
    }

    #[test]
    fn resolve_guards_cyclic_refs_and_preserves_root_const() -> Result<(), &'static str> {
        let mut heap = ConstHeap::default();
        let x = heap
            .alloc(Type::Int, false, ConstValue::Int(1))
            .ok_or("alloc x failed")?;
        let cr = heap
            .alloc(
                Type::Reference(Box::new(Type::Const(Box::new(Type::Int)))),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc cr failed")?;
        assert_eq!(heap.resolve(&Place::root(cr)), Some((x, true)));

        let r = heap
            .alloc(
                Type::Reference(Box::new(Type::Int)),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc r failed")?;
        assert_eq!(
            heap.resolve(&Place::root(r).with_const_access(true)),
            Some((x, true))
        );

        let a = heap
            .alloc(
                Type::Reference(Box::new(Type::Int)),
                false,
                ConstValue::Ref(Place::root(x)),
            )
            .ok_or("alloc a failed")?;
        if let Some(slot) = heap.get_mut(a) {
            slot.value = ConstValue::Ref(Place::root(a));
        }
        assert_eq!(heap.resolve(&Place::root(a)), None);
        Ok(())
    }
}
