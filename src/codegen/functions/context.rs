//! Per-function lowering state and lexical bindings.

use super::frame::CleanupEntry;
use crate::codegen::*;

pub(in crate::codegen) enum VarBinding {
    Local {
        name: String,
        previous_offset: Option<u32>,
        previous_type: Option<Type>,
        previous_try_depth: Option<u32>,
        previous_is_param: Option<bool>,
        previous_is_indirect: Option<bool>,
    },
    Static {
        name: String,
        previous_offset: Option<(u32, Type)>,
        previous_type: Option<Type>,
    },
    TypeOnly {
        name: String,
        previous_type: Option<Type>,
    },
}

pub type ScopeObjectEntry = (String, Type, u32, Option<usize>);

/// Per-function lowering state.
///
/// Local frame offsets grow monotonically for the whole function, even across
/// nested scopes, so a variable keeps one address for its entire lifetime.
/// Shadowed names are restored by `exit_scope`.
pub struct FunctionContext {
    pub fp_local: u32,
    pub scratch1: u32,
    pub scratch2: u32,
    pub scratch_i64: u32,
    pub scratch_f64: u32,
    pub scratch_f32: u32,
    pub ret_temp_i32: u32,
    pub ret_temp_i64: u32,
    pub ret_temp_f64: u32,
    pub exnref_local: u32,
    pub unwind_exnref_local: u32,
    pub max_catch_depth: u32,
    pub cleanup_mask_local: u32,
    pub last_exn_val_local: u32,
    pub cleanup_entries: Vec<CleanupEntry>,
    /// Frame offsets of extra cleanup mask words (i64 each), index 0 = word 1.
    pub cleanup_mask_extra_offsets: Vec<u32>,
    pub in_catch_all: bool,
    pub catch_depth: usize,
    /// Number of enclosing try blocks at the current lowering point.
    pub try_depth: u32,
    pub active_exception_slots: Vec<u32>,
    pub var_offsets: HashMap<String, u32>,
    pub var_is_param: HashMap<String, bool>,
    pub var_is_indirect: HashMap<String, bool>,
    /// Try depth at which each local was declared, for throw move-eligibility.
    pub var_try_depths: HashMap<String, u32>,
    pub var_types: HashMap<String, Type>,
    pub static_var_offsets: HashMap<String, (u32, Type)>,
    pub next_local_offset: u32,
    pub frame_size: i32,
    pub max_frame_align: u32,
    /// Byte positions of five-byte LEB placeholders for the frame size.
    pub frame_size_patches: Vec<usize>,
    /// Byte positions of five-byte LEB placeholders for `max_frame_align - 1`.
    pub frame_align_patches: Vec<usize>,
    /// Code offset after prologue, used for late mask-word initialization insertion.
    pub prologue_end: usize,
    /// Bindings shadowed by each active block, innermost last.
    pub(in crate::codegen) var_scopes: Vec<Vec<VarBinding>>,
    /// Objects to destroy at scope exit, in construction order: (name, ty, offset, cleanup_idx).
    pub scope_objects: Vec<Vec<ScopeObjectEntry>>,
    /// Cleanup entries for partially constructed aggregate locals.
    pub aggregate_cleanups: Vec<usize>,
    /// Statement temporaries: `(class, frame slot, needs destructor, cleanup_idx)`.
    pub temp_objects: Vec<(String, u32, bool, Option<usize>)>,
    /// Frame slots owned by statement temporaries. Cleanup runs after the
    /// branch that may not have created one, so they start zeroed.
    pub temp_cleanup_slots: Vec<u32>,
    /// Backing-array elements whose destructors run at full-expression end.
    pub initializer_list_temps: Vec<(String, u32)>,
    pub current_class: Option<String>,
    pub current_func_name: String,
    /// Frame slot holding the hidden varargs-block pointer of a variadic
    /// function.
    pub va_base_slot: Option<u32>,
    /// Reusable scratch slots for `__builtin_mul_overflow` lowered inside this
    /// function: `(a, b, mag, addr, neg)`.
    pub mul_overflow_slots: Option<(u32, u32, u32, u32, u32)>,
    /// Reusable scratch slots for two-argument `__builtin_ctzg` in this
    /// function: `(ctz, default)`.
    pub ctzg_slots: Option<(u32, u32)>,
    /// The position of the statement being lowered.
    pub line: usize,
    pub col: usize,
    pub return_type: Type,
    pub is_dtor: bool,
    /// Whether this ctor/dtor body initializes/destroys virtual bases
    /// (false for the base-object variant used for base subobjects).
    pub init_vbases: bool,
    pub is_reference_return: bool,
    pub is_main: bool,
}

impl Default for FunctionContext {
    fn default() -> Self {
        FunctionContext {
            fp_local: 0,
            scratch1: 1,
            scratch2: 2,
            scratch_i64: 3,
            scratch_f64: 4,
            scratch_f32: 5,
            ret_temp_i32: 6,
            ret_temp_i64: 7,
            ret_temp_f64: 8,
            exnref_local: 9,
            unwind_exnref_local: 9,
            max_catch_depth: 0,
            cleanup_mask_local: 10,
            last_exn_val_local: 11,
            cleanup_entries: Vec::new(),
            cleanup_mask_extra_offsets: Vec::new(),
            in_catch_all: false,
            catch_depth: 0,
            try_depth: 0,
            active_exception_slots: Vec::new(),
            var_offsets: HashMap::default(),
            var_is_param: HashMap::default(),
            var_is_indirect: HashMap::default(),
            var_try_depths: HashMap::default(),
            var_types: HashMap::default(),
            static_var_offsets: HashMap::default(),
            next_local_offset: 16,
            frame_size: 0,
            max_frame_align: 16,
            frame_size_patches: Vec::new(),
            frame_align_patches: Vec::new(),
            prologue_end: 0,
            var_scopes: vec![Vec::new()],
            scope_objects: vec![Vec::new()],
            aggregate_cleanups: Vec::new(),
            temp_objects: Vec::new(),
            temp_cleanup_slots: Vec::new(),
            initializer_list_temps: Vec::new(),
            current_class: None,
            current_func_name: String::new(),
            va_base_slot: None,
            mul_overflow_slots: None,
            ctzg_slots: None,
            line: 0,
            col: 0,
            return_type: Type::Void,
            is_dtor: false,
            init_vbases: true,
            is_reference_return: false,
            is_main: false,
        }
    }
}

impl FunctionContext {
    pub fn enter_scope(&mut self) {
        self.var_scopes.push(Vec::new());
    }

    pub fn exit_scope(&mut self) {
        let Some(bindings) = self.var_scopes.pop() else {
            return;
        };
        for binding in bindings.into_iter().rev() {
            match binding {
                VarBinding::Local {
                    name,
                    previous_offset,
                    previous_type,
                    previous_try_depth,
                    previous_is_param,
                    previous_is_indirect,
                } => {
                    restore_binding(&mut self.var_offsets, name.clone(), previous_offset);
                    restore_binding(&mut self.var_types, name.clone(), previous_type);
                    restore_binding(&mut self.var_try_depths, name.clone(), previous_try_depth);
                    restore_binding(&mut self.var_is_param, name.clone(), previous_is_param);
                    restore_binding(&mut self.var_is_indirect, name, previous_is_indirect);
                }
                VarBinding::Static {
                    name,
                    previous_offset,
                    previous_type,
                } => {
                    restore_binding(&mut self.static_var_offsets, name.clone(), previous_offset);
                    restore_binding(&mut self.var_types, name, previous_type);
                }
                VarBinding::TypeOnly {
                    name,
                    previous_type,
                } => restore_binding(&mut self.var_types, name, previous_type),
            }
        }
    }

    pub fn bind_local(&mut self, name: String, offset: u32, ty: Type) {
        self.bind_var_internal(name, offset, ty, (false, false));
    }

    pub fn bind_param(&mut self, name: String, offset: u32, ty: Type) {
        self.bind_var_internal(name, offset, ty, (true, false));
    }

    pub fn bind_indirect_param(&mut self, name: String, offset: u32, ty: Type) {
        self.bind_var_internal(name, offset, ty, (true, true));
    }

    fn bind_var_internal(
        &mut self,
        name: String,
        offset: u32,
        ty: Type,
        (is_param, is_indirect): (bool, bool),
    ) {
        let previous_offset = self.var_offsets.insert(name.clone(), offset);
        let previous_try_depth = self.var_try_depths.insert(name.clone(), self.try_depth);
        let previous_type = self.var_types.insert(name.clone(), ty);
        let previous_is_param = self.var_is_param.insert(name.clone(), is_param);
        let previous_is_indirect = self.var_is_indirect.insert(name.clone(), is_indirect);
        if let Some(scope) = self.var_scopes.last_mut() {
            scope.push(VarBinding::Local {
                name,
                previous_offset,
                previous_type,
                previous_try_depth,
                previous_is_param,
                previous_is_indirect,
            });
        }
    }

    pub fn bind_static(&mut self, name: String, offset: u32, ty: Type) {
        let previous_offset = self
            .static_var_offsets
            .insert(name.clone(), (offset, ty.clone()));
        let previous_type = self.var_types.insert(name.clone(), ty);
        if let Some(scope) = self.var_scopes.last_mut() {
            scope.push(VarBinding::Static {
                name,
                previous_offset,
                previous_type,
            });
        }
    }

    pub fn bind_type(&mut self, name: String, ty: Type) {
        let previous_type = self.var_types.insert(name.clone(), ty);
        if let Some(scope) = self.var_scopes.last_mut() {
            scope.push(VarBinding::TypeOnly {
                name,
                previous_type,
            });
        }
    }
}

fn restore_binding<T>(bindings: &mut HashMap<String, T>, name: String, previous: Option<T>) {
    if let Some(previous) = previous {
        bindings.insert(name, previous);
    } else {
        bindings.remove(&name);
    }
}
