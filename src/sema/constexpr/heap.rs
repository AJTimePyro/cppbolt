//! Object-ID arena for constexpr evaluation.
//!
//! Each local variable, struct field, and array element occupies its own
//! `ObjectSlot` identified by a monotonic `ObjectId`, so shadowing,
//! pointers, references, and mutable members share identity directly instead
//! of relying on flat string keys or synthetic prefixes.

#![allow(dead_code)]

use crate::ast::types::Type;
use crate::collections::HashMap;

/// Unique identity of a single allocated constexpr object, field, or element.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ObjectId(pub u32);

/// One step along a field or array-element access path from an `ObjectId`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PlaceStep {
    Field(String),
    Index(usize),
}

/// Stable address of a constexpr object or subobject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub root: ObjectId,
    pub path: Vec<PlaceStep>,
}

impl Place {
    pub(crate) fn root(id: ObjectId) -> Self {
        Self {
            root: id,
            path: Vec::new(),
        }
    }

    pub(crate) fn field(&self, name: impl Into<String>) -> Self {
        let mut path = self.path.clone();
        path.push(PlaceStep::Field(name.into()));
        Self {
            root: self.root,
            path,
        }
    }

    pub(crate) fn index(&self, idx: usize) -> Self {
        let mut path = self.path.clone();
        path.push(PlaceStep::Index(idx));
        Self {
            root: self.root,
            path,
        }
    }
}

/// Value stored inside one constexpr `ObjectSlot`.
#[derive(Clone, Debug)]
pub(crate) enum ConstValue {
    Int(i128),
    Float(f64),
    Pointer(Option<Place>),
    Ref(Place),
    Struct {
        class: String,
        fields: HashMap<String, ObjectId>,
    },
    Array {
        elem_ty: Type,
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
        let mut current_id = place.root;
        let mut current = self.get(current_id)?;
        let mut is_const = current.ty.is_const();
        if let ConstValue::Ref(target) = &current.value {
            return self.resolve(&Place {
                root: target.root,
                path: target
                    .path
                    .iter()
                    .chain(place.path.iter())
                    .cloned()
                    .collect(),
            });
        }
        for step in &place.path {
            match (step, &current.value) {
                (PlaceStep::Field(name), ConstValue::Struct { fields, .. }) => {
                    let field_id = *fields.get(name)?;
                    let field = self.get(field_id)?;
                    if let ConstValue::Ref(target) = &field.value {
                        let (resolved_id, target_const) = self.resolve(target)?;
                        current_id = resolved_id;
                        current = self.get(current_id)?;
                        is_const = target_const;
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

    pub(crate) fn read_int(&self, place: &Place) -> Option<i128> {
        let (id, _) = self.resolve(place)?;
        match self.get(id)?.value {
            ConstValue::Int(value) => Some(value),
            _ => None,
        }
    }

    /// Writes an integer value to `place` if it resolves to a mutable slot.
    /// Returns `false` if `place` is invalid or `const`-qualified.
    pub(crate) fn write_int(&mut self, place: &Place, value: i128) -> bool {
        let Some((id, is_const)) = self.resolve(place) else {
            return false;
        };
        if is_const {
            return false;
        }
        let Some(slot) = self.get_mut(id) else {
            return false;
        };
        slot.value = ConstValue::Int(value);
        true
    }

    pub(crate) fn read_float(&self, place: &Place) -> Option<f64> {
        let (id, _) = self.resolve(place)?;
        match self.get(id)?.value {
            ConstValue::Float(value) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn read_pointer(&self, place: &Place) -> Option<Option<Place>> {
        let (id, _) = self.resolve(place)?;
        match &self.get(id)?.value {
            ConstValue::Pointer(target) => Some(target.clone()),
            _ => None,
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
                ConstValue::Pointer(Some(Place::root(s))),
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

        let target = heap
            .read_pointer(&Place::root(ptr))
            .flatten()
            .ok_or("read_pointer failed")?;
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
                ConstValue::Pointer(Some(Place::root(x))),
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
        let pointee = heap
            .read_pointer(&Place::root(outer).field("p"))
            .flatten()
            .ok_or("read_pointer failed")?;
        assert!(heap.write_int(&pointee, 42));
        assert_eq!(heap.read_int(&Place::root(x)), Some(42));
        Ok(())
    }
}
