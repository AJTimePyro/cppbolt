mod memory_resource_wasm;
mod monotonic_buffer_resource_wasm;
mod native;
mod native_memory_resource_sync;
mod native_synchronized_pool_sync;
mod pmr_adversarial_audit;
mod pmr_compiler_semantics;
mod pmr_vector_wasm;
mod polymorphic_allocator_wasm;
mod pool_resource_wasm;

const TRACKING_RESOURCE: &str = include_str!("tracking_resource.h");
const POOL_TRACKING_RESOURCE: &str = concat!(
    "#include <cstddef>\n#include <memory_resource>\n#include <new>\n",
    include_str!("tracking_resource.h")
);
