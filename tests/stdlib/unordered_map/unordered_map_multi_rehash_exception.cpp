#include "rehash_exception_fixture.h"

// Throws the predicate at every comparison index of a rehash. Whenever it
// throws, the bucket array and every key must be unchanged ([unord.req.except]/2).
int main() {
    int thrown = 0;
    int failures = 0;
    for (int at = 1; at <= 40; ++at) {
        Table t;
        for (int i = 1; i <= 10; ++i)
            t.__emplace_multi(i, i * 10);
        t.max_load_factor() = 100.0f;
        int before_bc = (int)t.bucket_count();
        g_calls = 0;
        g_throw_at = at;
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
        if (!caught)
            continue;
        ++thrown;
        if (t.bucket_count() != (unsigned)before_bc || hits != 10 || t.size() != 10)
            ++failures;
    }
    std::printf("thrown=%d failures=%d\n", thrown, failures);
    return 0;
}
