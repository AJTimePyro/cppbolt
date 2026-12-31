//! Direct WebAssembly lowering of the typed AST (see mdBook internals/wasm-codegen.md).

mod allocation;
mod calls;
mod exceptions;
mod expressions;
mod functions;
mod member_pointers;
mod objects;
mod program;
mod statements;
#[cfg(test)]
mod tests;

pub(super) const UNCAUGHT_COUNT_GLOBAL: u32 = 3;
const HOST_EXIT_INDEX: u32 = 4;
const EXIT_TAG_INDEX: u32 = 1;
const ABRUPT_EXIT_TAG_INDEX: u32 = 2;

use crate::ast::types::{Type, WasmType};
use crate::ast::*;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;
use crate::runtime::memory_layout;
use crate::sema::{FunctionSig, Sema};
use crate::wasm::*;
use functions::context::FunctionContext;
pub(super) use member_pointers::operands::{MemberPointerCall, MemberPointerCmp};
use program::plan::Plan;
use program::reachability::{
    FuncCandidate, FuncDeclRef, check_stmt_has_new_delete, collect_address_taken_expr,
    collect_address_taken_stmt, collect_expr_calls, collect_stmt_calls, collect_type_lifecycle,
};

/// Decodes the `class@@mangled-name` marker sema writes onto the identifier of
/// a resolved `&Class::member` method address.
pub(crate) fn decode_member_pointer_name(name: &str) -> Option<(&str, &str)> {
    name.split_once("@@")
}

/// Mutable state for one compilation: the Wasm module, symbol offsets, and
/// the data/vtable/table bookkeeping shared by the lowering passes.
pub struct Codegen<'a> {
    pub max_memory_mb: u32,
    pub sema: &'a Sema,
    pub module: WasmModule,
    pub string_table: HashMap<String, u32>,
    pub wide_string_table: HashMap<(u32, String), u32>,
    pub next_data_offset: u32,
    pub func_indices: HashMap<String, u32>,
    pub func_printf: u32,
    exit_guard: Option<u32>,
    pub loop_depths: Vec<(u32, u32, usize, usize)>,
    pub current_block_depth: u32,
    /// Per class: `(vptr_offset_in_object, vtable_data_address)` for every
    /// polymorphic subobject of that class.
    pub vtable_offsets: HashMap<String, Vec<(u32, u32)>>,
    /// Synthesized vtable addresses for canonical exceptions absent from
    /// `struct_layouts`, keyed by exception `type_id`.
    pub canonical_exception_vtables: HashMap<u32, u32>,
    canonical_what_stubs: Vec<u32>,
    /// Nesting depth of converting-constructor temporaries; a self-referential
    /// conversion chain must error instead of overflowing the host stack.
    call_arg_temp_depth: u32,
    /// PMF registry block address/count (0 when no dropped tables exist):
    /// `(primary_table_addr, decl_id, secondary_addr)` triples.
    pub pmf_registry_addr: u32,
    pub pmf_registry_count: u32,
    /// RTTI data addresses (0 when unused): record directory, vtable side
    /// table, and per-class type ids by canonical class name.
    pub rtti_directory_addr: u32,
    pub rtti_side_addr: u32,
    pub rtti_side_count: u32,
    pub rtti_type_ids: HashMap<String, i32>,
    pub rtti_record_addrs: HashMap<String, u32>,
    pub rtti_extra_records: HashMap<String, u32>,
    pub rtti_next_id: i32,
    /// Per class: `(offset in object, vbtable address, subobject owner)` for
    /// every subobject carrying a vbptr.
    pub vbptr_offsets: HashMap<String, Vec<(u32, u32, String)>>,
    pub vtable_func_indices: Vec<u32>,
    pub t_i32_v: u32,
    pub global_offsets: HashMap<String, u32>,
    pub global_inits: Vec<(String, Type, Option<Expr>)>,
    pub static_local_guards: HashMap<String, u32>,
    pub dtor_head_offset: u32,
    pub func_table_indices: HashMap<String, u32>,
    pub dtor_table_indices: HashMap<String, u32>,
    /// The position of the statement being lowered.
    ///
    /// Lowering errors that cannot name an expression report this position,
    /// so a diagnostic never points at a fabricated line and column.
    pub current_line: usize,
    pub current_col: usize,
    pub current_scratch1: std::cell::Cell<u32>,
    pub current_scratch_i64: std::cell::Cell<u32>,
    depth: crate::depth::DepthCounters,
}

impl<'a> Codegen<'a> {
    pub fn new(sema: &'a Sema) -> Self {
        let mut module = WasmModule::new();

        // Type 0: (i32) -> void (print_char)
        let _t_i32_v = module.add_type(vec![TYPE_I32], vec![]);
        // Type 1: (i64, i32, i32, i32, i32) -> i32 (print_int)
        let t_print_int = module.add_type(
            vec![TYPE_I64, TYPE_I32, TYPE_I32, TYPE_I32, TYPE_I32],
            vec![TYPE_I32],
        );
        // Type 2: (f64, i32, i32, i32, i32) -> i32 (print_double)
        let t_print_double = module.add_type(
            vec![TYPE_F64, TYPE_I32, TYPE_I32, TYPE_I32, TYPE_I32],
            vec![TYPE_I32],
        );
        // Type 3: () -> i32 (read_char)
        let t_v_i32 = module.add_type(vec![], vec![TYPE_I32]);
        // Type 4: (i32) -> void (exit)
        let t_exit = module.add_type(vec![TYPE_I32], vec![]);
        // Tag 0: (i32) -> void (C++ exception tag)
        let t_tag = module.add_type(vec![TYPE_I32], vec![]);
        module.tags.push(t_tag);

        // Host imports
        module
            .imports
            .push(("env".to_string(), "print_char".to_string(), _t_i32_v));
        module
            .imports
            .push(("env".to_string(), "print_int".to_string(), t_print_int));
        module.imports.push((
            "env".to_string(),
            "print_double".to_string(),
            t_print_double,
        ));
        module
            .imports
            .push(("env".to_string(), "read_char".to_string(), t_v_i32));
        module
            .imports
            .push(("env".to_string(), "exit".to_string(), t_exit));

        let mut func_indices = HashMap::default();
        func_indices.insert("print_char".to_string(), 0);
        func_indices.insert("print_int".to_string(), 1);
        func_indices.insert("print_double".to_string(), 2);
        func_indices.insert("read_char".to_string(), 3);
        func_indices.insert("exit".to_string(), HOST_EXIT_INDEX);
        func_indices.insert("__cppbolt_exit_immediately_i".to_string(), HOST_EXIT_INDEX);
        let vtable_func_indices = Vec::new();
        let func_printf = 0;

        Self {
            sema,
            module,
            string_table: HashMap::default(),
            wide_string_table: HashMap::default(),
            next_data_offset: memory_layout::DATA_BASE,
            func_indices,
            func_printf,
            exit_guard: None,
            loop_depths: Vec::new(),
            current_block_depth: 0,
            vtable_offsets: HashMap::default(),
            canonical_exception_vtables: HashMap::default(),
            canonical_what_stubs: Vec::new(),
            call_arg_temp_depth: 0,
            pmf_registry_addr: 0,
            pmf_registry_count: 0,
            rtti_directory_addr: 0,
            rtti_side_addr: 0,
            rtti_side_count: 0,
            rtti_type_ids: HashMap::default(),
            rtti_record_addrs: HashMap::default(),
            rtti_extra_records: HashMap::default(),
            rtti_next_id: 0,
            vbptr_offsets: HashMap::default(),
            vtable_func_indices,
            t_i32_v: _t_i32_v,
            global_offsets: HashMap::default(),
            global_inits: Vec::new(),
            static_local_guards: HashMap::default(),
            dtor_head_offset: 0,
            func_table_indices: HashMap::default(),
            dtor_table_indices: HashMap::default(),
            current_line: 1,
            current_col: 1,
            current_scratch1: std::cell::Cell::new(0),
            current_scratch_i64: std::cell::Cell::new(0),
            max_memory_mb: 256,
            depth: crate::depth::DepthCounters::new(),
        }
    }
}

impl<'a> Codegen<'a> {
    /// The diagnostic for a broken internal invariant.
    ///
    /// The position is the statement being lowered, so the diagnostic never
    /// points at a fabricated line and column.
    pub(super) fn internal_error(&self, message: &str) -> CompileError {
        crate::internal_error!(self.current_line, self.current_col, "{message}")
    }
}

pub(super) fn promote_integer(ty: &Type) -> Type {
    ty.integer_promotion()
}

pub(super) fn arithmetic_common_type(left: &Type, right: &Type) -> Type {
    left.usual_arithmetic_conversion(right)
}
