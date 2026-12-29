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
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(&mut code, 4);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(&mut code, 5);
    code.push(OP_BLOCK);
    code.push(0x40);
    code.push(OP_LOOP);
    code.push(0x40);
    // if (i >= count) break;
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 5);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 3);
    code.push(OP_I32_GE_S);
    code.push(OP_BR_IF);
    write_u32(&mut code, 1);
    // if (load(registry + 12i) == primary && load(registry + 12i + 4) == decl_id) {
    //     result = load(registry + 12i + 8); break; }
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 2);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 5);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 12);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(&mut code, 2);
    write_u32(&mut code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 0);
    code.push(OP_I32_EQ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 2);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 5);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 12);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 4);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(&mut code, 2);
    write_u32(&mut code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 1);
    code.push(OP_I32_EQ);
    code.push(OP_IF);
    code.push(0x40);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 2);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 5);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 12);
    code.push(OP_I32_MUL);
    code.push(OP_I32_ADD);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 8);
    code.push(OP_I32_ADD);
    code.push(OP_I32_LOAD);
    write_u32(&mut code, 2);
    write_u32(&mut code, 0);
    code.push(OP_LOCAL_SET);
    write_u32(&mut code, 4);
    code.push(OP_BR);
    write_u32(&mut code, 3);
    code.push(OP_END);
    code.push(OP_END);
    // i += 1;
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 5);
    code.push(OP_I32_CONST);
    write_i32(&mut code, 1);
    code.push(OP_I32_ADD);
    code.push(OP_LOCAL_SET);
    write_u32(&mut code, 5);
    code.push(OP_BR);
    write_u32(&mut code, 0);
    code.push(OP_END);
    code.push(OP_END);
    code.push(OP_LOCAL_GET);
    write_u32(&mut code, 4);
    code.push(OP_RETURN);
    code.push(OP_END);
    (vec![(2, TYPE_I32)], code)
}
