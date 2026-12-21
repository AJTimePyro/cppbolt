#include "rehash_exception_fixture.h"

int main() {
    Table t;
    for (int i = 1; i <= 10; ++i)
        t.__emplace_multi(i, i * 10);
    t.max_load_factor() = 100.0f;
    int before_bc = (int)t.bucket_count();
    g_throw_at = g_calls + 1;
    int caught = 0;
    try {
        t.__rehash_multi(3);
    } catch (int) {
        caught = 1;
    }
    g_throw_at = -1;
    int hits = 0;
    for (int i = 1; i <= 10; ++i)
        if (t.find(i) != t.end())
            ++hits;
    std::printf("caught=%d bc_same=%d hits=%d size=%d\n", caught,
                (int)(t.bucket_count() == (unsigned)before_bc), hits, (int)t.size());
    return 0;
}
