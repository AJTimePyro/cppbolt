use super::POOL_TRACKING_RESOURCE;
use crate::common::{compile_err, run};

const POOLS: [&str; 2] = ["unsynchronized_pool_resource", "synchronized_pool_resource"];

fn source(pool: &str, body: &str) -> String {
    format!("{POOL_TRACKING_RESOURCE}\nusing Pool = std::pmr::{pool};\n{body}")
}

fn check(body: &str, expected: &str) -> Result<(), String> {
    for pool in POOLS {
        let actual = run(&source(pool, body)).map_err(|error| format!("{pool}: {error}"))?;
        assert_eq!(actual, expected, "{pool}");
    }
    Ok(())
}

#[test]
fn constructors_options_and_upstream_identity() -> Result<(), String> {
    let src = r#"
#include <cstdio>

int main() {
    std::pmr::memory_resource* nul = std::pmr::null_memory_resource();
    std::pmr::memory_resource* prev = std::pmr::set_default_resource(nul);

    std::pmr::pool_options small_opts;
    small_opts.max_blocks_per_chunk = 3;
    small_opts.largest_required_pool_block = 5;

    std::pmr::pool_options non_pow2;
    non_pow2.max_blocks_per_chunk = 24;
    non_pow2.largest_required_pool_block = 20;

    TrackingResource up;
    Pool p_def;
    Pool p_up(std::pmr::new_delete_resource());
    Pool p_small(small_opts);
    Pool p_custom(non_pow2, &up);
    Pool p_same(non_pow2, nul);

    std::pmr::set_default_resource(prev);

    auto o_def = p_def.options();
    auto o_small = p_small.options();
    auto o_custom = p_custom.options();
    auto o_same = p_same.options();

    // Upstream llvmorg-23.1.5 normalization:
    // min_blocks_per_chunk=16, smallest_block_size=8, default largest=(1<<20), max_blocks=(1<<20).
    std::printf("%d %d %d %d %d %d %d %d %d %d %d %d\n",
                p_def.upstream_resource() == nul,
                p_up.upstream_resource() == std::pmr::new_delete_resource(),
                p_small.upstream_resource() == nul,
                p_custom.upstream_resource() == &up && up.allocs == 0,
                o_def.max_blocks_per_chunk == (std::size_t(1) << 20),
                o_def.largest_required_pool_block == (std::size_t(1) << 20),
                o_small.max_blocks_per_chunk == 16,
                o_small.largest_required_pool_block == 8,
                o_custom.max_blocks_per_chunk == 24,
                o_custom.largest_required_pool_block == 32,
                o_same.max_blocks_per_chunk == o_custom.max_blocks_per_chunk &&
                    o_same.largest_required_pool_block == o_custom.largest_required_pool_block,
                p_def == p_def && p_def != p_up && p_def.is_equal(p_def) &&
                    !p_def.is_equal(p_up));
    return 0;
}
"#;
    check(src, "1 1 1 1 1 1 1 1 1 1 1 1\n")
}

#[test]
fn size_classes_reuse_and_chunk_growth() -> Result<(), String> {
    let src = r#"
#include <cstdio>

int main() {
    TrackingResource up;
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;

    Pool pool(opts, &up);
    void* a1 = pool.allocate(8, 8);
    void* a2 = pool.allocate(8, 8);
    int allocs_pool0 = up.allocs; // 1 for __fixed_pools_ + 1 for chunk 0
    pool.deallocate(a1, 8, 8);
    pool.deallocate(a2, 8, 8);
    void* r2 = pool.allocate(8, 8);
    void* r1 = pool.allocate(8, 8);
    int lifo_reuse = (a1 != a2) && (r2 == a2) && (r1 == a1) && (up.allocs == allocs_pool0);

    // Distinct size class (64 bytes) allocates its own chunk.
    void* b1 = pool.allocate(64, 8);
    int distinct_class = (b1 != nullptr) && (up.allocs == allocs_pool0 + 1);

    // Exhaust 64-byte chunk (16 blocks) to force chunk growth.
    void* blocks[20];
    for (int i = 0; i < 20; ++i)
        blocks[i] = pool.allocate(64, 8);
    int grew = up.allocs > allocs_pool0 + 1 && blocks[19] != nullptr;
    for (int i = 0; i < 20; ++i)
        pool.deallocate(blocks[i], 64, 8);
    pool.deallocate(b1, 64, 8);
    pool.deallocate(r1, 8, 8);
    pool.deallocate(r2, 8, 8);

    std::printf("%d %d %d\n", lifo_reuse, distinct_class, grew);
    return 0;
}
"#;
    check(src, "1 1 1\n")
}

#[test]
fn oversized_alignment_and_zero_byte() -> Result<(), String> {
    let src = r#"
#include <cstdio>

static bool aligned(void* p, std::size_t a) {
    return (reinterpret_cast<std::size_t>(p) & (a - 1)) == 0;
}

int main() {
    TrackingResource up;
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;
    Pool pool(opts, &up);

    // Zero-byte allocation uses smallest pool.
    void* z = pool.allocate(0, 1);
    int z_ok = (z != nullptr) && aligned(z, 8);
    // Both requests bypass the fixed pools. Free the older allocation first.
    void* big = pool.allocate(256, 16);
    void* oa = pool.allocate(16, 64);
    int d0 = up.deallocs;
    pool.deallocate(big, 256, 16);
    int big_ok = (big != nullptr) && aligned(big, 16) && (up.deallocs == d0 + 1);
    int d1 = up.deallocs;
    int oa_aligned = (oa != nullptr) && aligned(oa, 64);
    pool.deallocate(oa, 16, 64);
    int oa_ok = oa_aligned && (up.deallocs == d1 + 1);
    pool.deallocate(z, 0, 1);

    std::printf("%d %d %d\n", z_ok, big_ok, oa_ok);
    return 0;
}
"#;
    check(src, "1 1 1\n")
}

#[test]
fn release_reuse_and_destructor_accounting() -> Result<(), String> {
    let src = r#"
#include <cstdio>

int main() {
    TrackingResource up;
    int mid_ok = 0;
    {
        std::pmr::pool_options opts;
        opts.max_blocks_per_chunk = 16;
        opts.largest_required_pool_block = 64;
        Pool pool(opts, &up);

        (void)pool.allocate(16, 8);
        (void)pool.allocate(32, 8);
        (void)pool.allocate(256, 32);

        pool.release();
        int r1 = (up.live_blocks == 0) && (up.live_bytes == 0) && (up.deallocs == up.allocs);
        pool.release();
        int r2 = (up.live_blocks == 0) && (up.deallocs == up.allocs);

        void* x = pool.allocate(16, 8);
        void* y = pool.allocate(512, 64);
        mid_ok = r1 && r2 && (x != nullptr) && (y != nullptr) && (up.live_blocks >= 2);
    }
    std::printf("%d %d %d\n", mid_ok, up.live_blocks == 0 && up.live_bytes == 0, up.deallocs == up.allocs);
    return 0;
}
"#;
    check(src, "1 1 1\n")
}

#[test]
fn upstream_failure_and_overflow_bounds() -> Result<(), String> {
    let src = r#"
#include <cstdio>

int main() {
    Pool nul_pool(std::pmr::null_memory_resource());
    int nul_threw = 0;
    try {
        (void)nul_pool.allocate(16, 8);
    } catch (const std::bad_alloc&) {
        nul_threw = 1;
    }

    TrackingResource up;
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;
    Pool pool(opts, &up);
    void* p = pool.allocate(16, 8);

    up.fail_next = true;
    int adhoc_threw = 0;
    try {
        (void)pool.allocate(256, 32);
    } catch (const std::bad_alloc&) {
        adhoc_threw = 1;
    }

    int ov1 = 0;
    try {
        (void)pool.allocate(static_cast<std::size_t>(-1), 8);
    } catch (const std::bad_alloc&) {
        ov1 = 1;
    }
    int ov2 = 0;
    try {
        (void)pool.allocate(static_cast<std::size_t>(-1) - 16, 16);
    } catch (const std::bad_alloc&) {
        ov2 = 1;
    }

    pool.deallocate(p, 16, 8);
    void* p2 = pool.allocate(16, 8);
    std::printf("%d %d %d %d %d %d\n", nul_threw, p != nullptr, adhoc_threw, ov1, ov2, p2 == p);
    return 0;
}
"#;
    check(src, "1 1 1 1 1 1\n")
}

#[test]
fn independent_instances_polymorphic_and_monotonic_upstream() -> Result<(), String> {
    let src = r#"
#include <cstdio>

bool check_resources(std::pmr::memory_resource* first, std::pmr::memory_resource* second) {
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;
    Pool p1(opts, first);
    Pool p2(opts, second);
    int eq_ok = (p1 == p1) && (p1 != p2) && p1.is_equal(p1) && !p1.is_equal(p2);

    std::pmr::polymorphic_allocator<int> pa(&p1);
    std::pmr::polymorphic_allocator<int> pb(&p2);
    int* x = pa.allocate(4);
    int* y = pb.allocate(4);
    for (int i = 0; i < 4; ++i) {
        pa.construct(x + i, i + 1);
        pb.construct(y + i, (i + 1) * 10);
    }
    int sum = 0;
    for (int i = 0; i < 4; ++i) {
        sum += x[i] + y[i];
        pa.destroy(x + i);
        pb.destroy(y + i);
    }
    pa.deallocate(x, 4);
    pb.deallocate(y, 4);
    return eq_ok && pa != pb && sum == 110;
}

int main() {
    alignas(64) unsigned char arena[4096];
    std::pmr::monotonic_buffer_resource mbr(arena, sizeof(arena), std::pmr::null_memory_resource());
    bool same_upstream = check_resources(&mbr, &mbr);
    mbr.release();
    bool different_upstreams = check_resources(&mbr, std::pmr::new_delete_resource());
    std::printf("%d %d\n", same_upstream, different_upstreams);
    return 0;
}
"#;
    check(src, "1 1\n")
}

#[test]
fn negative_deleted_copy_and_assignment() -> Result<(), String> {
    let copy_ctor = r#"
int main() {
    Pool a;
    Pool b(a);
    return 0;
}
"#;
    let copy_assign = r#"
int main() {
    Pool a;
    Pool b;
    b = a;
    return 0;
}
"#;
    for pool in POOLS {
        let err_ctor = compile_err(&source(pool, copy_ctor))?;
        assert!(
            err_ctor.contains("deleted") || err_ctor.contains("copy"),
            "{pool}: unexpected copy-ctor error: {err_ctor}"
        );
        let err_assign = compile_err(&source(pool, copy_assign))?;
        assert!(
            err_assign.contains("deleted") || err_assign.contains("operator="),
            "{pool}: unexpected copy-assign error: {err_assign}"
        );
    }
    Ok(())
}
