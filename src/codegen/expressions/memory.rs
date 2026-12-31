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
            code.push(OP_DROP);
            Self::emit_null_member_pointer(member_type, code);
            return;
        }
        if self.try_emit_member_pointer_conversion(from, to, code)
            || self.try_emit_struct_pointer_conversion(from, to, code)
        {
            return;
        }
        if from.to_wasm_type() != to.to_wasm_type() {
            Self::emit_scalar_conversion(from, to, code);
        }
        emit_integer_narrowing(to, code);
    }

    fn try_emit_member_pointer_conversion(
        &self,
        from: &Type,
        to: &Type,
        code: &mut Vec<u8>,
    ) -> bool {
        let (
            Type::MemberPointer {
                class_name: s_from,
                member_type: m_from,
            },
            Type::MemberPointer {
                class_name: s_to, ..
            },
        ) = (from, to)
        else {
            return false;
        };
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
        true
    }

    fn try_emit_struct_pointer_conversion(
        &self,
        from: &Type,
        to: &Type,
        code: &mut Vec<u8>,
    ) -> bool {
        let (Type::Pointer(f_inner), Type::Pointer(t_inner)) = (from, to) else {
            return false;
        };
        let (Type::Struct(s_from), Type::Struct(s_to)) =
            (f_inner.strip_const(), t_inner.strip_const())
        else {
            return false;
        };
        if s_from == s_to {
            return false;
        }
        let to_virtual_base = self.sema.struct_layouts.get(s_from).is_some_and(|l| {
            l.virtual_bases
                .iter()
                .any(|vb| vb == s_to || self.sema.base_subobject_offset(vb, s_to).is_some())
        });
        if to_virtual_base {
            let s = self.current_scratch1.get();
            if s != 0 {
                code.push(OP_LOCAL_TEE);
                write_u32(code, s);
                code.push(OP_IF);
                code.push(TYPE_I32);
                code.push(OP_LOCAL_GET);
                write_u32(code, s);
                self.emit_base_adjustment(
                    &Type::Struct(s_to.clone()),
                    &Type::Struct(s_from.clone()),
                    code,
                );
                code.push(OP_ELSE);
                code.push(OP_I32_CONST);
                write_i32(code, 0);
                code.push(OP_END);
            } else {
                self.emit_base_adjustment(
                    &Type::Struct(s_to.clone()),
                    &Type::Struct(s_from.clone()),
                    code,
                );
            }
            return true;
        }
        if let Some(offset) = self.sema.base_subobject_offset(s_from, s_to) {
            if offset != 0 {
                self.emit_guarded_pointer_adjustment(offset, true, code);
            }
            return true;
        }
        if let Some(offset) = self.sema.base_subobject_offset(s_to, s_from) {
            if offset != 0 {
                self.emit_guarded_pointer_adjustment(offset, false, code);
            }
            return true;
        }
        false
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
        let (Some(f), Some(t)) = (
            self.sema.struct_layouts.get(s_from),
            self.sema.struct_layouts.get(s_to),
        ) else {
            return (Vec::new(), Vec::new());
        };
        let encoded_adj = |layout: &crate::sema::StructLayout, owner: &str, vptr_offset: usize| {
            self.pmf_vb_adj(layout, owner, vptr_offset)
                .unwrap_or(vptr_offset as i64)
        };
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
        let find_target_slot = |key: &crate::sema::VirtualKey| -> Option<(i64, usize)> {
            let pos = |slots: &[crate::sema::VTableSlotInfo]| {
                slots
                    .iter()
                    .position(|s| !s.is_deleting_dtor && &s.key == key)
            };
            t.vtables
                .iter()
                .find_map(|tt| {
                    pos(&tt.slots).map(|j| (encoded_adj(t, &tt.owner, tt.vptr_offset), j))
                })
                .or_else(|| {
                    t.dropped_vtables.iter().find_map(|tt| {
                        pos(&tt.slots)
                            .and_then(|j| self.pmf_decl_id(&tt.owner).map(|d| (-(4097 + d), j)))
                    })
                })
        };
        let (mut pairs, mut traps) = (Vec::new(), Vec::new());
        for (adj_from, slots) in from_tables {
            for (i, slot) in slots
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.is_deleting_dtor)
            {
                let from_val = (adj_from << 32) | (((i as i64) << 1) | 1);
                if let Some((adj_to, j)) = find_target_slot(&slot.key) {
                    let to_val = (adj_to << 32) | (((j as i64) << 1) | 1);
                    if from_val != to_val {
                        pairs.push((from_val, to_val));
                    }
                } else if adj_from < 0 && adj_from > -4097 {
                    // Virtual-base descriptor without a target slot: trap instead
                    // of dispatching through the wrong table (see ADR 0017).
                    traps.push(from_val);
                }
            }
        }
        (pairs, traps)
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
        let emit_cmp_if = |code: &mut Vec<u8>, val: i64| {
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I64_CONST);
            write_i64(code, val);
            code.extend([OP_I64_EQ, OP_IF, TYPE_I64]);
        };
        let emit_add_offset = |code: &mut Vec<u8>| {
            code.push(OP_LOCAL_GET);
            write_u32(code, s);
            code.push(OP_I64_CONST);
            write_i64(code, (offset as i64) << 32);
            code.push(OP_I64_ADD);
        };
        code.push(OP_LOCAL_TEE);
        write_u32(code, s);
        code.extend([OP_I64_EQZ, OP_IF, TYPE_I64, OP_I64_CONST, 0, OP_ELSE]);
        for &trap_val in trap_descriptors {
            emit_cmp_if(code, trap_val);
            code.extend([OP_UNREACHABLE, OP_ELSE]);
        }
        for &(from_val, to_val) in descriptor_remaps {
            emit_cmp_if(code, from_val);
            code.push(OP_I64_CONST);
            write_i64(code, to_val);
            code.push(OP_ELSE);
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, s);
        code.extend([OP_I64_CONST, 1, OP_I64_AND, OP_I64_EQZ, OP_IF, TYPE_I64]);
        emit_add_offset(code);
        code.push(OP_ELSE);
        // Odd unremapped virtual descriptor: negative adj keeps owner encoding;
        // non-negative adj with nonzero offset has no target slot, so trap.
        code.push(OP_LOCAL_GET);
        write_u32(code, s);
        code.extend([
            OP_I64_CONST,
            32,
            OP_I64_SHR_S,
            OP_I32_WRAP_I64,
            OP_I32_CONST,
            0,
            OP_I32_LT_S,
            OP_IF,
            TYPE_I64,
        ]);
        code.push(OP_LOCAL_GET);
        write_u32(code, s);
        code.push(OP_ELSE);
        if offset == 0 {
            emit_add_offset(code);
        } else {
            code.push(OP_UNREACHABLE);
        }
        for _ in 0..(trap_descriptors.len() + descriptor_remaps.len() + 3) {
            code.push(OP_END);
        }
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
