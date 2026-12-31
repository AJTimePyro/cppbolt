use crate::wasm::opcodes::*;
use crate::wasm::*;

/// Emits `i32 pmf_registry_lookup(i32 primary_table, i32 decl_id,
/// i32 registry, i32 count)`.
///
/// The registry holds `(primary_table_addr, decl_id, secondary_addr)`
/// triples (12 bytes each) for dropped (cell-colliding) vtable tables.
/// Returns the secondary table address for `(primary_table, decl_id)`,
/// or 0 when no triple matches (standalone object: the caller falls
/// back to the loaded primary table).
pub fn emit_pmf_registry_lookup() -> FuncBody {
    // Locals: 0 primary_table, 1 decl_id, 2 registry, 3 count, 4 result, 5 i.
    let mut code = Vec::new();
    let emit_load_entry = |code: &mut Vec<u8>, field_off: i32| {
        code.extend([OP_LOCAL_GET, 2, OP_LOCAL_GET, 5, OP_I32_CONST]);
        write_i32(code, 12);
        code.extend([OP_I32_MUL, OP_I32_ADD]);
        if field_off != 0 {
            code.push(OP_I32_CONST);
            write_i32(code, field_off);
            code.push(OP_I32_ADD);
        }
        code.extend([OP_I32_LOAD, 2, 0]);
    };
    for local in [4u8, 5] {
        code.extend([OP_I32_CONST, 0, OP_LOCAL_SET, local]);
    }
    code.extend([OP_BLOCK, 0x40, OP_LOOP, 0x40]);
    // if (i >= count) break;
    code.extend([OP_LOCAL_GET, 5, OP_LOCAL_GET, 3, OP_I32_GE_S, OP_BR_IF, 1]);
    // if (load(registry + 12i) == primary && load(registry + 12i + 4) == decl_id) {
    //     result = load(registry + 12i + 8); break; }
    emit_load_entry(&mut code, 0);
    code.extend([OP_LOCAL_GET, 0, OP_I32_EQ, OP_IF, 0x40]);
    emit_load_entry(&mut code, 4);
    code.extend([OP_LOCAL_GET, 1, OP_I32_EQ, OP_IF, 0x40]);
    emit_load_entry(&mut code, 8);
    code.extend([OP_LOCAL_SET, 4, OP_BR, 3, OP_END, OP_END]);
    // i += 1;
    code.extend([
        OP_LOCAL_GET,
        5,
        OP_I32_CONST,
        1,
        OP_I32_ADD,
        OP_LOCAL_SET,
        5,
    ]);
    code.extend([OP_BR, 0, OP_END, OP_END, OP_LOCAL_GET, 4, OP_RETURN, OP_END]);
    (vec![(2, TYPE_I32)], code)
}
