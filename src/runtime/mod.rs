//! Emitted runtime helpers: printf formatting, the allocator, and traps.
//!
//! See the mdBook guide at `docs/book/internals/runtime.md`.

pub mod allocator;
pub mod format;
pub mod memory_layout;
pub mod pmf_registry;
pub mod rtti;
pub mod trap;

pub use allocator::{emit_free, emit_malloc};
pub use format::emit_printf;
pub use pmf_registry::emit_pmf_registry_lookup;
pub use rtti::{emit_dynamic_cast, emit_typeid_lookup};
pub use trap::emit_pure_virtual_trap;
