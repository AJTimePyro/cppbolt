//! Virtual table construction for record layouts.

use super::layout_types::{LayoutAccumulator, VTableInfo, VTableSlotInfo};
use crate::sema::*;

pub(in crate::sema) struct VTableBuildInput<'a> {
    pub class_name: &'a str,
    pub base_classes: &'a [String],
    pub acc: &'a LayoutAccumulator,
    pub has_vtable: bool,
    pub virtual_set: &'a [String],
    pub virtual_offsets: &'a [(String, usize)],
    pub own_vptr_offset: usize,
}

impl Sema {
    pub(in crate::sema) fn build_vtables(
        &self,
        input: &VTableBuildInput<'_>,
    ) -> (Vec<VTableInfo>, Vec<VTableInfo>) {
        let VTableBuildInput {
            class_name,
            base_classes,
            acc,
            has_vtable,
            virtual_set,
            virtual_offsets,
            own_vptr_offset,
        } = *input;
        // Physical vptr location for a base subobject: when the base's
        // primary vptr lives in a virtual base subobject, it sits at that
        // subobject's complete-object offset in this class, not at the
        // base's standalone offset.
        let vptr_location = |base_offset: usize, bl: &StructLayout| -> Option<usize> {
            let first = bl.vtables.first()?;
            if virtual_set.contains(&first.owner) {
                let voff = virtual_offsets
                    .iter()
                    .find(|(n, _)| n == &first.owner)
                    .map(|(_, o)| *o)?;
                // first.vptr_offset is measured in the base's standalone
                // layout; rebase it on the owner's complete-object offset.
                Some(voff + first.vptr_offset - first.owner_offset)
            } else {
                Some(base_offset + first.vptr_offset)
            }
        };
        if !has_vtable {
            return (Vec::new(), Vec::new());
        }
        let as_slots = |keys: &[VirtualKey]| -> Vec<VTableSlotInfo> {
            keys.iter()
                .map(|key| VTableSlotInfo {
                    is_deleting_dtor: key.name == "__deleting_dtor",
                    key: key.clone(),
                })
                .collect()
        };
        let primary = base_classes.iter().find_map(|base| {
            let layout = self.struct_layouts.get(base)?;
            if !layout.has_vtable {
                return None;
            }
            let base_offset = acc
                .base_offsets
                .iter()
                .find(|(name, _)| name == base)
                .map(|(_, off)| *off)?;
            // The base's vptr may live inside it at a nonzero offset when the
            // base itself inherited polymorphism from a non-primary base.
            let vptr_offset = vptr_location(base_offset, layout).unwrap_or(base_offset);
            Some((base.clone(), base_offset, vptr_offset))
        });
        let mut tables = Vec::new();
        let mut dropped = Vec::new();
        if let Some((owner, owner_offset, vptr_offset)) = primary {
            tables.push(VTableInfo {
                owner,
                vptr_offset,
                owner_offset,
                slots: as_slots(&acc.vtable_slots),
            });
        }
        for (base_name, base_offset) in &acc.base_offsets {
            let Some(bl) = self.struct_layouts.get(base_name) else {
                continue;
            };
            if !bl.has_vtable {
                continue;
            }
            let Some(first) = bl.vtables.first() else {
                continue;
            };
            // Several subobjects can share one physical vptr. Installing two
            // tables there would overwrite the first one's slots.
            let Some(vptr_offset) = vptr_location(*base_offset, bl) else {
                continue;
            };
            if tables.iter().any(|t| t.vptr_offset == vptr_offset) {
                // Cell collision: the table cannot be installed, but its
                // slot list is still needed (registry-encoded PMFs and
                // direct dispatch consult it), so keep it as dropped.
                dropped.push(VTableInfo {
                    owner: base_name.clone(),
                    vptr_offset,
                    owner_offset: *base_offset,
                    slots: first.slots.clone(),
                });
                continue;
            }
            tables.push(VTableInfo {
                owner: base_name.clone(),
                vptr_offset,
                owner_offset: *base_offset,
                slots: first.slots.clone(),
            });
        }
        if tables.is_empty() {
            tables.push(VTableInfo {
                owner: class_name.to_string(),
                vptr_offset: own_vptr_offset,
                owner_offset: 0,
                slots: as_slots(&acc.vtable_slots),
            });
        }
        (tables, dropped)
    }

    /// Adds newly introduced virtual methods to the inherited slot list.
    ///
    /// A virtual destructor occupies two slots: the destructor and the
    /// deleting destructor used by `delete` on a base pointer.
    pub(in crate::sema) fn layout_vtable_slots(
        &mut self,
        methods: &[FunctionDecl],
        base_classes: &[String],
        has_vtable: bool,
        vtable_slots: &mut Vec<VirtualKey>,
    ) {
        if !has_vtable {
            return;
        }
        // An override of a virtual declared in *any* base (including a
        // secondary polymorphic base) replaces that base's slot; it does not
        // introduce a new slot in the primary table.
        let mut inherited: Vec<VirtualKey> = vtable_slots.clone();
        for base in base_classes {
            if let Some(bl) = self.struct_layouts.get(base) {
                for key in &bl.vtable_slots {
                    if !inherited.contains(key) {
                        inherited.push(key.clone());
                    }
                }
            }
        }
        for m in methods {
            let key = VirtualKey::from_decl(self, m);
            if key.is_destructor() {
                let is_virt_dtor = m.is_virtual || inherited.contains(&key);
                if is_virt_dtor && !vtable_slots.contains(&key) {
                    vtable_slots.push(key);
                    vtable_slots.push(VirtualKey::new("__deleting_dtor"));
                }
            } else if (m.is_virtual || inherited.contains(&key)) && !vtable_slots.contains(&key) {
                vtable_slots.push(key);
            }
        }
    }
}
