//! Record layout data types.

use crate::sema::*;

/// One entry of a per-subobject virtual table.
#[derive(Debug, Clone)]
pub struct VTableSlotInfo {
    /// Semantic identity of the virtual function in this slot.
    pub key: VirtualKey,
    /// The deleting-destructor companion slot (no ordinary call targets it).
    pub is_deleting_dtor: bool,
}

/// One virtual table belonging to a base subobject of a complete object.
///
/// A polymorphic class with several polymorphic bases has one vptr (and one
/// table) per such subobject. `vptr_offset` is measured from the start of the
/// complete object; the primary table is normally at offset zero.
#[derive(Debug, Clone)]
pub struct VTableInfo {
    /// Class of the subobject that owns this vptr.
    pub owner: String,
    /// Offset of the vptr from the start of the complete object.
    pub vptr_offset: usize,
    /// Offset of the base subobject that owns this vptr (may differ from
    /// vptr_offset when the base inherited its vptr from another base).
    pub owner_offset: usize,
    /// Slots in dispatch order.
    pub slots: Vec<VTableSlotInfo>,
}

pub(in crate::sema) fn element_struct_name(ty: &Type) -> Option<&str> {
    match ty.strip_const() {
        Type::Struct(name) => Some(name),
        Type::Array(elem, _) => element_struct_name(elem),
        _ => None,
    }
}

/// The declaration of one record plus the source position used for layout
/// diagnostics.
pub(crate) struct RecordLayout<'a> {
    pub(in crate::sema) name: &'a str,
    pub(in crate::sema) is_class: bool,
    pub(in crate::sema) is_final: bool,
    pub(in crate::sema) base_classes: &'a [String],
    pub(in crate::sema) base_access: &'a [crate::ast::BaseAccess],
    pub(in crate::sema) base_virtual: &'a [bool],
    pub(in crate::sema) fields: &'a [StructFieldDecl],
    pub(in crate::sema) methods: &'a [FunctionDecl],
    pub(in crate::sema) private_members: &'a [String],
    pub(in crate::sema) protected_members: &'a [String],
    pub(in crate::sema) mutable_members: &'a [String],
    pub(in crate::sema) line: usize,
    pub(in crate::sema) col: usize,
    pub(in crate::sema) alignment: Option<usize>,
}

/// Accumulates the offsets, fields and vtable slots produced while laying out
/// one record.
pub(in crate::sema) struct LayoutAccumulator {
    pub(in crate::sema) offset: usize,
    pub(in crate::sema) max_align: usize,
    pub(in crate::sema) struct_fields: Vec<StructField>,
    pub(in crate::sema) base_offsets: Vec<(String, usize)>,
    pub(in crate::sema) direct_base_offsets: Vec<(String, usize)>,
    pub(in crate::sema) vtable_slots: Vec<VirtualKey>,
}

impl LayoutAccumulator {
    pub(in crate::sema) fn new() -> Self {
        Self {
            offset: 0,
            max_align: 1,
            struct_fields: Vec::new(),
            base_offsets: Vec::new(),
            direct_base_offsets: Vec::new(),
            vtable_slots: Vec::new(),
        }
    }

    /// Rounds the running offset up to the alignment and keeps an empty record
    /// at least one byte large.
    ///
    /// The pass runs twice while laying out a record: the first pass aligns the
    /// fields, the second re-aligns the one-byte minimum of an empty record.
    pub(in crate::sema) fn round_up(&mut self) {
        if self.max_align > 0 && !self.offset.is_multiple_of(self.max_align) {
            self.offset += self.max_align - (self.offset % self.max_align);
        }
        if self.offset == 0 {
            self.offset = 1;
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructField {
    pub name: String,
    pub ty: Type,
    pub offset: usize,
    pub default_init: Option<Expr>,
    /// A `mutable` member keeps its non-const type through a const object.
    pub is_mutable: bool,
}

/// Physical layout of one record.
///
/// `fields` includes inherited fields flattened into the object, while
/// `base_offsets` records where each base subobject starts. `vtable_slots` is
/// in slot order and includes the virtual destructor's special slots.
#[derive(Debug, Clone)]
pub struct StructLayout {
    pub is_class: bool,
    pub is_final: bool,
    pub has_user_declared_constructors: bool,
    pub base_classes: Vec<String>,
    pub base_access: Vec<crate::ast::BaseAccess>,
    /// Parallel to `base_classes`: whether the direct base is virtual.
    pub base_virtual: Vec<bool>,
    /// Transitive virtual bases in layout order.
    pub virtual_bases: Vec<String>,
    /// Offset of each virtual base subobject in this complete object.
    pub virtual_base_offsets: Vec<(String, usize)>,
    /// Size of the non-virtual part (everything before the virtual base
    /// subobjects), aligned as a standalone object.
    pub nonvirtual_size: usize,
    /// Offset of the hidden virtual-base-table pointer, present when the
    /// class has virtual bases. It points to a block holding, per entry of
    /// `virtual_bases`, the delta from this subobject to that virtual base
    /// subobject in the most-derived object.
    pub vbptr_offset: Option<usize>,
    pub base_offsets: Vec<(String, usize)>,
    /// Direct bases in declaration order, with their offsets in this class
    /// (virtual base offsets are patched in after non-virtual layout).
    pub direct_base_offsets: Vec<(String, usize)>,
    pub fields: Vec<StructField>,
    pub size: usize,
    pub align: usize,
    pub has_vtable: bool,
    pub vtable_slots: Vec<VirtualKey>,
    pub vtables: Vec<VTableInfo>,
    /// Tables dropped because their vptr cell collides with an installed
    /// table's cell (secondary base under a shared virtual base). Their
    /// slots exist nowhere installed; codegen emits them uninstalled and
    /// reaches them through the PMF registry (see ADR 0017).
    pub dropped_vtables: Vec<VTableInfo>,
    pub private_members: crate::collections::HashSet<String>,
    /// Members declared protected; a subset of `private_members`.
    pub protected_members: crate::collections::HashSet<String>,
    pub is_abstract: bool,
    pub pure_virtuals: crate::collections::HashSet<String>,
    pub final_methods: Vec<VirtualKey>,
}
