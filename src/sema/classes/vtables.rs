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
        if !input.has_vtable {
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
        let mut tables = Vec::new();
        let mut dropped = Vec::new();
        if let Some((owner, owner_offset, vptr_offset)) = self.find_primary_vtable_base(input) {
            tables.push(VTableInfo {
                owner,
                vptr_offset,
                owner_offset,
                slots: as_slots(&input.acc.vtable_slots),
            });
        }
        for (base_name, base_offset) in &input.acc.base_offsets {
            let Some(bl) = self
                .struct_layouts
                .get(base_name)
                .filter(|bl| bl.has_vtable)
            else {
                continue;
            };
            let Some(first) = bl.vtables.first() else {
                continue;
            };
            let Some(vptr_offset) = Self::vptr_location(*base_offset, bl, input) else {
                continue;
            };
            let info = VTableInfo {
                owner: base_name.clone(),
                vptr_offset,
                owner_offset: *base_offset,
                slots: first.slots.clone(),
            };
            // Cell collision: keep the dropped table so PMF registries and
            // direct dispatch can still consult its slot list.
            if tables.iter().any(|t| t.vptr_offset == vptr_offset) {
                dropped.push(info);
            } else {
                tables.push(info);
            }
        }
        if tables.is_empty() {
            tables.push(VTableInfo {
                owner: input.class_name.to_string(),
                vptr_offset: input.own_vptr_offset,
                owner_offset: 0,
                slots: as_slots(&input.acc.vtable_slots),
            });
        }
        (tables, dropped)
    }

    /// Physical vptr offset for a base subobject, rebasing onto the virtual
    /// base's complete-object offset when the primary vptr lives there.
    fn vptr_location(
        base_offset: usize,
        bl: &StructLayout,
        input: &VTableBuildInput<'_>,
    ) -> Option<usize> {
        let first = bl.vtables.first()?;
        if bl.virtual_bases.contains(&first.owner) && input.virtual_set.contains(&first.owner) {
            let voff = input
                .virtual_offsets
                .iter()
                .find(|(n, _)| n == &first.owner)
                .map(|(_, o)| *o)?;
            let inner = first.vptr_offset.checked_sub(first.owner_offset)?;
            Some(voff + inner)
        } else {
            Some(base_offset + first.vptr_offset)
        }
    }

    fn find_primary_vtable_base(
        &self,
        input: &VTableBuildInput<'_>,
    ) -> Option<(String, usize, usize)> {
        input.base_classes.iter().find_map(|base| {
            let layout = self.struct_layouts.get(base).filter(|l| l.has_vtable)?;
            let base_offset = input
                .acc
                .base_offsets
                .iter()
                .find(|(name, _)| name == base)
                .map(|(_, off)| *off)?;
            let vptr_offset =
                Self::vptr_location(base_offset, layout, input).unwrap_or(base_offset);
            Some((base.clone(), base_offset, vptr_offset))
        })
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
