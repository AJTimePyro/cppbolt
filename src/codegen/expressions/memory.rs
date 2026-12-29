use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Emits the canonical null value for a pointer-to-member type.
    ///
    /// Data-member pointers use `-1` because offset `0` is a valid member
    /// offset; member-function pointers use the all-zero 64-bit descriptor.
    pub(in crate::codegen) fn emit_null_member_pointer(member_type: &Type, code: &mut Vec<u8>) {
        if matches!(member_type.strip_const(), Type::Function { .. }) {
            code.push(OP_I64_CONST);
            write_i64(code, 0);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, -1);
        }
    }
    /// Emits a store of the value on top of the stack to `[address + offset]`.
    /// The address is already on the stack below the value.
    pub(in crate::codegen) fn emit_store(&self, ty: &Type, offset: u32, code: &mut Vec<u8>) {
        match ty.strip_const() {
            Type::Bool | Type::Char | Type::SignedChar => {
                code.push(OP_I32_STORE8);
                write_u32(code, 0);
                write_u32(code, offset);
            }
            Type::UnsignedChar => {
                code.push(OP_I32_STORE8);
                write_u32(code, 0);
                write_u32(code, offset);
            }
            Type::Short | Type::UnsignedShort | Type::Char16 => {
                code.push(OP_I32_STORE16);
                write_u32(code, 1);
                write_u32(code, offset);
            }
            Type::Int
            | Type::UnsignedInt
            | Type::Long
            | Type::UnsignedLong
            | Type::WideChar
            | Type::Char32
            | Type::Pointer(_)
            | Type::Reference(_)
            | Type::RvalueReference(_) => {
                code.push(OP_I32_STORE);
                write_u32(code, 2);
                write_u32(code, offset);
            }
            Type::Enum(e) => {
                let underlying = (*e.underlying).clone();
                self.emit_store(&underlying, offset, code)
            }
            Type::LongLong | Type::UnsignedLongLong => {
                code.push(OP_I64_STORE);
                write_u32(code, 3);
                write_u32(code, offset);
            }
            Type::Float => {
                code.push(OP_F32_STORE);
                write_u32(code, 2);
                write_u32(code, offset);
            }
            Type::Double | Type::LongDouble => {
                code.push(OP_F64_STORE);
                write_u32(code, 3);
                write_u32(code, offset);
            }
            Type::MemberPointer { member_type, .. } => {
                if matches!(member_type.strip_const(), Type::Function { .. }) {
                    code.push(OP_I64_STORE);
                    write_u32(code, 3);
                    write_u32(code, offset);
                } else {
                    code.push(OP_I32_STORE);
                    write_u32(code, 2);
                    write_u32(code, offset);
                }
            }
            _ => {
                code.push(OP_I32_STORE);
                write_u32(code, 2);
                write_u32(code, offset);
            }
        }
    }

    /// Emits a bit-preserving reinterpret conversion between ILP32 scalars/pointers.
    pub(in crate::codegen) fn emit_reinterpret_conversion(
        &self,
        from: &Type,
        to: &Type,
        code: &mut Vec<u8>,
    ) {
        let from_wasm = from.to_wasm_type();
        let to_wasm = to.to_wasm_type();
        if from_wasm == to_wasm {
            return;
        }
        if from_wasm == Some(WasmType::I32) && to_wasm == Some(WasmType::I64) {
            code.push(OP_I64_EXTEND_I32_U);
        } else if from_wasm == Some(WasmType::I64) && to_wasm == Some(WasmType::I32) {
            code.push(OP_I32_WRAP_I64);
        }
    }

    /// Emits a representation conversion and then normalizes narrow integers.
    ///
    /// All sub-word integer types live in `i32` locals, so a cast must
    /// explicitly truncate and re-extend the value to its declared width.
    pub(in crate::codegen) fn emit_conversion(&self, from: &Type, to: &Type, code: &mut Vec<u8>) {
        let from = from.strip_const().strip_reference();
        let to = to.strip_const().strip_reference();
        if to == &Type::Bool && from != &Type::Bool {
            Self::emit_bool_conversion(from, code);
            return;
        }
        if from == to {
            return;
        }
        if (matches!(from, Type::Nullptr) || from.is_integer())
            && let Type::MemberPointer { member_type, .. } = to
        {
            // Sema only permits integer -> member pointer conversions for the
            // null pointer constant `0`; every other integer is rejected before
            // codegen. Emit the canonical null representation so that `0` and
            // `nullptr` compare equal and have the right Wasm value type.
            code.push(OP_DROP);
            Self::emit_null_member_pointer(member_type, code);
            return;
        }
        if let (
            Type::MemberPointer {
                class_name: s_from,
                member_type: m_from,
            },
            Type::MemberPointer {
                class_name: s_to, ..
            },
        ) = (from, to)
        {
            // Conversions involving a virtual base keep the descriptor
            // adjustment declaring-class-relative; the receiver adjustment
            // at apply time resolves the dynamic delta instead.
            let involves_virtual = self
                .sema
                .struct_layouts
                .get(s_from)
                .is_some_and(|l| l.virtual_bases.contains(s_to))
                || self
                    .sema
                    .struct_layouts
                    .get(s_to)
                    .is_some_and(|l| l.virtual_bases.contains(s_from));
            if s_from != s_to
                && !involves_virtual
                && let Some(sub_offset) = self.sema.base_subobject_offset(s_to, s_from)
                && sub_offset != 0
            {
                if matches!(m_from.strip_const(), Type::Function { .. }) {
                    self.emit_pmf_conversion_adjustment(s_from, s_to, sub_offset, code);
                } else {
                    self.emit_guarded_member_data_ptr_adjustment(sub_offset, code);
                }
            }
            return;
        }
        if let (Type::Pointer(f_inner), Type::Pointer(t_inner)) = (from, to)
            && let (Type::Struct(s_from), Type::Struct(s_to)) =
                (f_inner.strip_const(), t_inner.strip_const())
            && s_from != s_to
        {
            // Upward conversion to a virtual base (or a base of one)
            // needs the dynamic delta.
            let to_virtual_base = self.sema.struct_layouts.get(s_from).is_some_and(|l| {
                l.virtual_bases
                    .iter()
                    .any(|vb| vb == s_to || self.sema.base_subobject_offset(vb, s_to).is_some())
            });
            if to_virtual_base {
                self.emit_base_adjustment(
                    &Type::Struct(s_to.clone()),
                    &Type::Struct(s_from.clone()),
                    code,
                );
                return;
            }
            if let Some(offset) = self.sema.base_subobject_offset(s_from, s_to) {
                if offset != 0 {
                    self.emit_guarded_pointer_adjustment(offset, true, code);
                }
                return;
            } else if let Some(offset) = self.sema.base_subobject_offset(s_to, s_from) {
                if offset != 0 {
                    self.emit_guarded_pointer_adjustment(offset, false, code);
                }
                return;
            }
        }
        if from.to_wasm_type() == to.to_wasm_type() {
            emit_integer_narrowing(to, code);
            return;
        }
        Self::emit_scalar_conversion(from, to, code);
        emit_integer_narrowing(to, code);
    }

    pub(in crate::codegen) fn emit_guarded_pointer_adjustment(
        &self,
        offset: usize,
        is_add: bool,
        code: &mut Vec<u8>,
    ) {
        let s = self.current_scratch1.get();
        if s != 0 {
            code.push(OP_LOCAL_TEE);
            write_u32(code, s);
            code.push(OP_IF);
            code.push(TYPE_I32);
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            code.push(if is_add { OP_I32_ADD } else { OP_I32_SUB });
            code.push(OP_ELSE);
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_END);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            code.push(if is_add { OP_I32_ADD } else { OP_I32_SUB });
        }
    }

    fn emit_guarded_member_func_ptr_adjustment(&self, offset: usize, code: &mut Vec<u8>) {
        let s = self.current_scratch_i64.get();
        if s != 0 {
            code.push(OP_LOCAL_TEE);
            write_u32(code, s);
            code.push(OP_I64_EQZ);
            code.push(OP_IF);
            code.push(TYPE_I64);
            code.push(OP_I64_CONST);
            write_i64(code, 0);
            code.push(OP_ELSE);
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I64_CONST);
            write_i64(code, (offset as i64) << 32);
            code.push(OP_I64_ADD);
            code.push(OP_END);
        } else {
            code.push(OP_I64_CONST);
            write_i64(code, (offset as i64) << 32);
            code.push(OP_I64_ADD);
        }
    }

    /// Member-function-pointer conversion adjustment. Non-virtual
    /// descriptors (even low bit) take the static offset addition.
    /// Virtual descriptors (odd low bit) keep their adj: a negative adj
    /// encodes a virtual-base owner index (see formation in
    /// member_pointers/emit.rs) and is remapped into the target class's
    /// virtual_bases numbering; a non-negative adj takes the static add.
    fn emit_pmf_conversion_adjustment(
        &self,
        s_from: &str,
        s_to: &str,
        offset: usize,
        code: &mut Vec<u8>,
    ) {
        let s = self.current_scratch_i64.get();
        if s == 0 {
            self.emit_guarded_member_func_ptr_adjustment(offset, code);
            return;
        }
        let (descriptor_remaps, trap_descriptors) = self.pmf_descriptor_remaps(s_from, s_to);
        Self::emit_pmf_descriptor_chain(s, offset, code, &trap_descriptors, &descriptor_remaps);
    }

    /// Host-side descriptor remap computation for pmf conversion: pairs
    /// (from_val, to_val) plus trap descriptors with no target slot.
    fn pmf_descriptor_remaps(&self, s_from: &str, s_to: &str) -> (Vec<(i64, i64)>, Vec<i64>) {
        // Full descriptor remaps: cppbolt slot numbering and adj encoding
        // are per-layout, so a converted virtual descriptor may need a new
        // slot index and/or a new encoded adj (virtual-base owner index in
        // the target class's numbering). Descriptors are matched by their
        // slot's virtual key across the two layouts.
        fn encoded_adj(layout: &crate::sema::StructLayout, owner: &str, vptr_offset: usize) -> i64 {
            match layout.virtual_bases.iter().position(|vb| vb == owner) {
                Some(idx) => -(idx as i64) - 1,
                None => vptr_offset as i64,
            }
        }
        let (descriptor_remaps, trap_descriptors): (Vec<(i64, i64)>, Vec<i64>) = {
            let from_layout = self.sema.struct_layouts.get(s_from);
            let to_layout = self.sema.struct_layouts.get(s_to);
            match (from_layout, to_layout) {
                (Some(f), Some(t)) => {
                    let mut pairs = Vec::new();
                    let mut traps = Vec::new();
                    // Source descriptors come from installed tables and
                    // from dropped tables (registry-encoded).
                    let mut from_tables: Vec<(i64, &Vec<crate::sema::VTableSlotInfo>)> = f
                        .vtables
                        .iter()
                        .map(|tf| (encoded_adj(f, &tf.owner, tf.vptr_offset), &tf.slots))
                        .collect();
                    for tf in &f.dropped_vtables {
                        if let Some(d) = self.pmf_decl_id(&tf.owner) {
                            from_tables.push((-(4097 + d), &tf.slots));
                        }
                    }
                    for (adj_from, slots) in from_tables {
                        for (i, slot) in slots.iter().enumerate() {
                            if slot.is_deleting_dtor {
                                continue;
                            }
                            // Installed target slots win; dropped target
                            // slots encode as registry descriptors.
                            let found = t
                                .vtables
                                .iter()
                                .find_map(|tt| {
                                    tt.slots
                                        .iter()
                                        .position(|s2| !s2.is_deleting_dtor && s2.key == slot.key)
                                        .map(|j| (encoded_adj(t, &tt.owner, tt.vptr_offset), j))
                                })
                                .or_else(|| {
                                    t.dropped_vtables.iter().find_map(|tt| {
                                        tt.slots
                                            .iter()
                                            .position(|s2| {
                                                !s2.is_deleting_dtor && s2.key == slot.key
                                            })
                                            .and_then(|j| {
                                                self.pmf_decl_id(&tt.owner)
                                                    .map(|d| (-(4097 + d), j))
                                            })
                                    })
                                });
                            let from_val = (adj_from << 32) | (((i as i64) << 1) | 1);
                            if let Some((adj_to, j)) = found {
                                let to_val = (adj_to << 32) | (((j as i64) << 1) | 1);
                                if from_val != to_val {
                                    pairs.push((from_val, to_val));
                                }
                            } else if adj_from < 0 && adj_from > -4097 {
                                // Negative adj encodes a virtual-base owner;
                                // without a target slot this descriptor would
                                // silently dispatch through the primary
                                // table's slot at apply time (secondary-base
                                // new virtuals; see ADR 0017). Trap instead.
                                // Registry descriptors (adj <= -4097) pass
                                // through untouched (defensive).
                                traps.push(from_val);
                            }
                        }
                    }
                    (pairs, traps)
                }
                _ => (Vec::new(), Vec::new()),
            }
        };
        (descriptor_remaps, trap_descriptors)
    }

    /// Emits the trap/remap if-chain over descriptor values, ending in
    /// the odd-descriptor tail handling; closes every opened if.
    fn emit_pmf_descriptor_chain(
        s: u32,
        offset: usize,
        code: &mut Vec<u8>,
        trap_descriptors: &[i64],
        descriptor_remaps: &[(i64, i64)],
    ) {
        code.push(OP_LOCAL_TEE);
        write_u32(code, s);
        code.push(OP_I64_EQZ);
        code.push(OP_IF);
        code.push(TYPE_I64);
        code.push(OP_I64_CONST);
        write_i64(code, 0);
        code.push(OP_ELSE);
        for trap_val in trap_descriptors {
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I64_CONST);
            write_i64(code, *trap_val);
            code.push(OP_I64_EQ);
            code.push(OP_IF);
            code.push(TYPE_I64);
            code.push(OP_UNREACHABLE);
            code.push(OP_ELSE);
        }
        for (from_val, to_val) in descriptor_remaps {
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I64_CONST);
            write_i64(code, *from_val);
            code.push(OP_I64_EQ);
            code.push(OP_IF);
            code.push(TYPE_I64);
            code.push(OP_I64_CONST);
            write_i64(code, *to_val);
            code.push(OP_ELSE);
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, s);
        code.push(OP_I64_CONST);
        write_i64(code, 1);
        code.push(OP_I64_AND);
        code.push(OP_I64_EQZ);
        code.push(OP_IF);
        code.push(TYPE_I64);
        code.push(OP_LOCAL_GET);
        write_u32(code, s);
        code.push(OP_I64_CONST);
        write_i64(code, (offset as i64) << 32);
        code.push(OP_I64_ADD);
        code.push(OP_ELSE);
        // Odd: virtual descriptor not remapped above. Negative adj keeps
        // its owner encoding (index already correct in target numbering
        // when no remap matched); non-negative adj takes the static add.
        // With a nonzero offset and no remap pair, the slot key exists in
        // neither the target's installed nor dropped tables: the static
        // add would silently dispatch through the wrong slot, so trap.
        code.push(OP_LOCAL_GET);
        write_u32(code, s);
        code.push(OP_I64_CONST);
        write_i64(code, 32);
        code.push(OP_I64_SHR_S);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_CONST);
        write_i32(code, 0);
        code.push(OP_I32_LT_S);
        code.push(OP_IF);
        code.push(TYPE_I64);
        code.push(OP_LOCAL_GET);
        write_u32(code, s);
        code.push(OP_ELSE);
        if offset == 0 {
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I64_CONST);
            write_i64(code, (offset as i64) << 32);
            code.push(OP_I64_ADD);
        } else {
            code.push(OP_UNREACHABLE);
        }
        code.push(OP_END);
        code.push(OP_END);
        for _ in descriptor_remaps {
            code.push(OP_END);
        }
        for _ in trap_descriptors {
            code.push(OP_END);
        }
        code.push(OP_END);
    }

    fn emit_guarded_member_data_ptr_adjustment(&self, offset: usize, code: &mut Vec<u8>) {
        let s = self.current_scratch1.get();
        if s != 0 {
            code.push(OP_LOCAL_TEE);
            write_u32(code, s);
            code.push(OP_I32_CONST);
            write_i32(code, -1);
            code.push(OP_I32_EQ);
            code.push(OP_IF);
            code.push(TYPE_I32);
            code.push(OP_I32_CONST);
            write_i32(code, -1);
            code.push(OP_ELSE);
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            code.push(OP_I32_ADD);
            code.push(OP_END);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            code.push(OP_I32_ADD);
        }
    }

    fn emit_bool_conversion(from: &Type, code: &mut Vec<u8>) {
        match from {
            Type::Float => {
                code.push(OP_F32_CONST);
                code.extend_from_slice(&0.0f32.to_le_bytes());
                code.push(OP_F32_NE);
            }
            Type::Double | Type::LongDouble => {
                code.push(OP_F64_CONST);
                code.extend_from_slice(&0.0f64.to_le_bytes());
                code.push(OP_F64_NE);
            }
            ty if ty.is_i64() => {
                code.push(OP_I64_EQZ);
                code.push(OP_I32_EQZ);
            }
            Type::MemberPointer { member_type, .. } => {
                if matches!(member_type.strip_const(), Type::Function { .. }) {
                    code.push(OP_I64_EQZ);
                    code.push(OP_I32_EQZ);
                } else {
                    code.push(OP_I32_CONST);
                    write_i32(code, -1);
                    code.push(OP_I32_NE);
                }
            }
            _ => {
                code.push(OP_I32_CONST);
                write_i32(code, 0);
                code.push(OP_I32_NE);
            }
        }
    }

    fn emit_scalar_conversion(from: &Type, to: &Type, code: &mut Vec<u8>) {
        if to.is_i64() {
            if matches!(from, Type::Double | Type::LongDouble) {
                code.push(if to.is_signed() {
                    OP_I64_TRUNC_F64_S
                } else {
                    OP_I64_TRUNC_F64_U
                });
            } else if from == &Type::Float {
                code.push(if to.is_signed() {
                    OP_I64_TRUNC_F32_S
                } else {
                    OP_I64_TRUNC_F32_U
                });
            } else if from.is_integer() || from.is_pointer() || from.is_reference() {
                if from.is_signed() {
                    code.push(OP_I64_EXTEND_I32_S);
                } else {
                    code.push(OP_I64_EXTEND_I32_U);
                }
            }
        } else if from.is_i64() {
            if to.is_integer() || to.is_pointer() || to.is_reference() {
                code.push(OP_I32_WRAP_I64);
            } else if matches!(to, Type::Double | Type::LongDouble) {
                code.push(if from.is_signed() {
                    OP_F64_CONVERT_I64_S
                } else {
                    OP_F64_CONVERT_I64_U
                });
            } else if to == &Type::Float {
                code.push(if from.is_signed() {
                    OP_F32_CONVERT_I64_S
                } else {
                    OP_F32_CONVERT_I64_U
                });
            }
        } else if from == &Type::Float && to.is_integer() {
            code.push(if to.is_signed() {
                OP_I32_TRUNC_F32_S
            } else {
                OP_I32_TRUNC_F32_U
            });
        } else if matches!(from, Type::Double | Type::LongDouble) && to.is_integer() {
            code.push(if to.is_signed() {
                OP_I32_TRUNC_F64_S
            } else {
                OP_I32_TRUNC_F64_U
            });
        } else if from.is_integer() && to == &Type::Float {
            code.push(if from.is_signed() {
                OP_F32_CONVERT_I32_S
            } else {
                OP_F32_CONVERT_I32_U
            });
        } else if from.is_integer() && matches!(to, Type::Double | Type::LongDouble) {
            code.push(if from.is_signed() {
                OP_F64_CONVERT_I32_S
            } else {
                OP_F64_CONVERT_I32_U
            });
        } else if from == &Type::Float && matches!(to, Type::Double | Type::LongDouble) {
            code.push(OP_F64_PROMOTE_F32);
        } else if matches!(from, Type::Double | Type::LongDouble) && to == &Type::Float {
            code.push(OP_F32_DEMOTE_F64);
        }
    }

    /// Emits a load of `ty` from `[address + offset]`.
    pub(in crate::codegen) fn emit_load(&self, ty: &Type, offset: u32, code: &mut Vec<u8>) {
        match ty.strip_const() {
            Type::Char | Type::SignedChar => {
                code.push(OP_I32_LOAD8_S);
                write_u32(code, 0);
                write_u32(code, offset);
            }
            Type::Bool | Type::UnsignedChar => {
                code.push(OP_I32_LOAD8_U);
                write_u32(code, 0);
                write_u32(code, offset);
            }
            Type::Short => {
                code.push(OP_I32_LOAD16_S);
                write_u32(code, 1);
                write_u32(code, offset);
            }
            Type::UnsignedShort | Type::Char16 => {
                code.push(OP_I32_LOAD16_U);
                write_u32(code, 1);
                write_u32(code, offset);
            }
            Type::Int
            | Type::UnsignedInt
            | Type::Long
            | Type::UnsignedLong
            | Type::WideChar
            | Type::Char32
            | Type::Pointer(_)
            | Type::Reference(_)
            | Type::RvalueReference(_) => {
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, offset);
            }
            Type::Enum(e) => {
                let underlying = (*e.underlying).clone();
                self.emit_load(&underlying, offset, code)
            }
            Type::LongLong | Type::UnsignedLongLong => {
                code.push(OP_I64_LOAD);
                write_u32(code, 3);
                write_u32(code, offset);
            }
            Type::Float => {
                code.push(OP_F32_LOAD);
                write_u32(code, 2);
                write_u32(code, offset);
            }
            Type::Double | Type::LongDouble => {
                code.push(OP_F64_LOAD);
                write_u32(code, 3);
                write_u32(code, offset);
            }
            Type::MemberPointer { member_type, .. } => {
                if matches!(member_type.strip_const(), Type::Function { .. }) {
                    code.push(OP_I64_LOAD);
                    write_u32(code, 3);
                    write_u32(code, offset);
                } else {
                    code.push(OP_I32_LOAD);
                    write_u32(code, 2);
                    write_u32(code, offset);
                }
            }
            _ => {
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, offset);
            }
        }
    }
}

/// Restores the canonical i32 representation of a narrow integer type.
fn emit_integer_narrowing(ty: &Type, code: &mut Vec<u8>) {
    match ty.strip_const() {
        Type::Char | Type::SignedChar => code.push(OP_I32_EXTEND8_S),
        Type::Short => code.push(OP_I32_EXTEND16_S),
        Type::UnsignedChar => {
            code.push(OP_I32_CONST);
            write_i32(code, 0xff);
            code.push(OP_I32_AND);
        }
        Type::UnsignedShort | Type::Char16 => {
            code.push(OP_I32_CONST);
            write_i32(code, 0xffff);
            code.push(OP_I32_AND);
        }
        Type::Enum(e) => emit_integer_narrowing(&e.underlying, code),
        _ => {}
    }
}
