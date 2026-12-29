use crate::wasm::opcodes::*;
use crate::wasm::*;

/// Emits `i32 dynamic_cast(i32 src, i32 src_vptr_off, i32 src_id, i32 tgt_id)`.
///
/// `directory` holds one record address per type id; each record is
/// `[name_ptr, type_id, pair_count, (base_id, offset)*]` with offsets
/// relative to the complete object. `side_table` holds
/// `(vtable_address, type_id)` pairs for every installed vtable.
/// A negative `tgt_id` requests the most-derived address (void* cast).
/// Returns 0 (null) when the target is not a base of the dynamic type.
pub fn emit_dynamic_cast(directory: u32, side_table: u32, side_count: u32) -> FuncBody {
    // Locals:
    // 0: src (param)
    // 1: src_vptr_off (param)
    // 2: src_id (param)
    // 3: tgt_id (param)
    // 4: vptr
    // 5: dyn_id
    // 6: i
    // 7: rec
    // 8: cnt
    // 9: src_off
    // 10: tgt_off
    // 11: found
    // 12: complete
    let mut code = Vec::new();

    emit_dyn_cast_prologue(&mut code);
    emit_dyn_id_scan(&mut code, side_table, side_count);
    emit_dyn_record_load(&mut code, directory);

    // Search record pairs for src_id (local 2 -> src_off local 9).
    emit_record_search(&mut code, 2, 9);

    // if (!found) return 0; complete = src - src_off;
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 11);
    code.push(OP_I32_EQZ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 9);
    code.push(OP_I32_SUB);
    code.push(OP_LOCAL_SET);
    write_u32(&mut code, 12);
    // if (tgt_id < 0) return complete;
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 3);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_I32_LT_S);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 12);
    code.push(OP_RETURN);
    code.push(OP_END);

    emit_record_search(&mut code, 3, 10);

    // if (!found) return 0; return complete + tgt_off;
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 11);
    code.push(OP_I32_EQZ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 12);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 10);
    code.push(OP_I32_ADD);
    code.push(OP_RETURN);
    code.push(OP_END);
    (vec![(9, TYPE_I32)], code)
}

fn emit_dyn_record_load(code: &mut Vec<u8>, directory: u32) {
    // if (dyn_id < 0) return 0;
    code.push(OP_LOCAL_GET);
    write_u32(code, 5);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_I32_LT_S);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);

    // rec = load(directory + 4*dyn_id); cnt = load(rec+8)
    code.push(OP_I32_CONST);
    write_i32(code, directory as i32);
    code.push(OP_LOCAL_GET);
    write_u32(code, 5);
    code.push(OP_I32_CONST);
    write_i32(code, 4);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, 7);
    code.push(OP_LOCAL_GET);
    write_u32(code, 7);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 8);
    code.push(OP_LOCAL_SET);
    write_u32(code, 8);
}

/// `if (!found) return 0;` shared by both record searches.
fn emit_found_or_return_zero(code: &mut Vec<u8>) {
    code.push(OP_LOCAL_GET);
    write_u32(code, 11);
    code.push(OP_I32_EQZ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);
}

fn emit_dyn_cast_prologue(code: &mut Vec<u8>) {
    // if (src == 0) return 0;
    code.push(OP_LOCAL_GET);
    write_u32(code, 0);
    code.push(OP_I32_EQZ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);

    // vptr = load(src + src_vptr_off)
    code.push(OP_LOCAL_GET);
    write_u32(code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(code, 1);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, 4);
}

fn emit_dyn_id_scan(code: &mut Vec<u8>, side_table: u32, side_count: u32) {
    // dyn_id = -1; for (i = 0; i < side_count; ++i) {
    //   if (load(side+8i) == vptr) { dyn_id = load(side+8i+4); break; } }
    code.push(OP_I32_CONST);
    write_i32(code, -1);
    code.push(OP_LOCAL_SET);
    write_u32(code, 5);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, 6);
    code.push(OP_BLOCK);
    code.push(0x40);
    code.push(OP_LOOP);
    code.push(0x40);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_I32_CONST);
    write_i32(code, side_count as i32);
    code.push(OP_I32_GE_S);
    code.push(OP_BR_IF);
    write_u32(code, 1);
    code.push(OP_I32_CONST);
    write_i32(code, side_table as i32);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_I32_CONST);
    write_i32(code, 8);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(code, 4);
    code.push(OP_I32_EQ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(code, side_table as i32);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_I32_CONST);
    write_i32(code, 8);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 4);
    code.push(OP_LOCAL_SET);
    write_u32(code, 5);
    code.push(OP_BR);
    write_u32(code, 2);
    code.push(OP_END);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_I32_CONST);
    write_i32(code, 1);
    code.push(OP_I32_ADD);
    code.push(OP_LOCAL_SET);
    write_u32(code, 6);
    code.push(OP_BR);
    write_u32(code, 0);
    code.push(OP_END);
    code.push(OP_END);
}

/// Search record pairs for an id (param local -> off local).
fn emit_record_search(code: &mut Vec<u8>, id_local: u32, off_local: u32) {
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, off_local);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, 11);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, 6);
    code.push(OP_BLOCK);
    code.push(0x40);
    code.push(OP_LOOP);
    code.push(0x40);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_LOCAL_GET);
    write_u32(code, 8);
    code.push(OP_I32_GE_S);
    code.push(OP_BR_IF);
    write_u32(code, 1);
    code.push(OP_LOCAL_GET);
    write_u32(code, 7);
    code.push(OP_I32_CONST);
    write_i32(code, 12);
    code.push(OP_I32_ADD);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_I32_CONST);
    write_i32(code, 8);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(code, id_local);
    code.push(OP_I32_EQ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_LOCAL_GET);
    write_u32(code, 7);
    code.push(OP_I32_CONST);
    write_i32(code, 16);
    code.push(OP_I32_ADD);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_I32_CONST);
    write_i32(code, 8);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, off_local);
    code.push(OP_I32_CONST);
    write_i32(code, 1);
    code.push(OP_LOCAL_SET);
    write_u32(code, 11);
    code.push(OP_BR);
    write_u32(code, 2);
    code.push(OP_END);
    code.push(OP_LOCAL_GET);
    write_u32(code, 6);
    code.push(OP_I32_CONST);
    write_i32(code, 1);
    code.push(OP_I32_ADD);
    code.push(OP_LOCAL_SET);
    write_u32(code, 6);
    code.push(OP_BR);
    write_u32(code, 0);
    code.push(OP_END);
    code.push(OP_END);
}

/// Emits `i32 typeid_of(i32 src, i32 src_vptr_off)`: the RTTI record
/// pointer for the dynamic type of the polymorphic object at `src`,
/// or 0 when `src` is null or its vtable is unknown.
pub fn emit_typeid_lookup(directory: u32, side_table: u32, side_count: u32) -> FuncBody {
    // Locals: 0 src, 1 vptr_off (params), 2 vptr, 3 dyn_id, 4 i
    let mut code = Vec::new();

    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 0);
    code.push(OP_I32_EQZ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);

    emit_typeid_scan(&mut code, side_table, side_count);

    // if (dyn_id < 0) return 0; return load(directory + 4*dyn_id);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 3);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_I32_LT_S);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);
    code.push(OP_I32_CONST);
    write_i32(&mut code, directory as i32);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 3);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 4);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(&mut code, 2);
    write_u32(&mut code, 0);
    code.push(OP_RETURN);
    code.push(OP_END);

    (vec![(3, TYPE_I32)], code)
}

/// Pushes the address of side-table entry `i` (local 4); entries are
/// `(vtable_address, type_id)` pairs.
fn emit_typeid_side_entry(code: &mut Vec<u8>, side_table: u32) {
    code.push(OP_I32_CONST);
    write_i32(code, side_table as i32);
    code.push(OP_LOCAL_GET);
    write_u32(code, 4);
    code.push(OP_I32_CONST);
    write_i32(code, 8);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
}

/// `vptr = load(src + vptr_off); dyn_id = -1;` then scans the side table
/// for the vtable match, storing its type id in local 3.
fn emit_typeid_scan(code: &mut Vec<u8>, side_table: u32, side_count: u32) {
    code.push(OP_LOCAL_GET);
    write_u32(code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(code, 1);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, 2);
    code.push(OP_I32_CONST);
    write_i32(code, -1);
    code.push(OP_LOCAL_SET);
    write_u32(code, 3);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(code, 4);
    code.push(OP_BLOCK);
    code.push(0x40);
    code.push(OP_LOOP);
    code.push(0x40);
    code.push(OP_LOCAL_GET);
    write_u32(code, 4);
    code.push(OP_I32_CONST);
    write_i32(code, side_count as i32);
    code.push(OP_I32_GE_S);
    code.push(OP_BR_IF);
    write_u32(code, 1);
    emit_typeid_side_entry(code, side_table);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(code, 2);
    code.push(OP_I32_EQ);
    code.push(OP_IF);
    code.push(0x40);
    emit_typeid_side_entry(code, side_table);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, 4);
    code.push(OP_LOCAL_SET);
    write_u32(code, 3);
    code.push(OP_BR);
    write_u32(code, 2);
    code.push(OP_END);
    code.push(OP_LOCAL_GET);
    write_u32(code, 4);
    code.push(OP_I32_CONST);
    write_i32(code, 1);
    code.push(OP_I32_ADD);
    code.push(OP_LOCAL_SET);
    write_u32(code, 4);
    code.push(OP_BR);
    write_u32(code, 0);
    code.push(OP_END);
    code.push(OP_END);
}
