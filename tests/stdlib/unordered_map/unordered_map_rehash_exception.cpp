#include <cstdio>
#include <detail/containers/hash_table.h>

int g_calls = 0;
int g_throw_at = -1;

struct ThrowingEq {
    bool operator()(int a, int b) const {
        ++g_calls;
        if (g_calls == g_throw_at)
            throw 7;
        return a == b;
    }
};

typedef std::pair<const int, int> Value;
typedef std::__hash_table_hasher<int, Value, std::hash<int> > Hasher;
typedef std::__hash_table_equal<int, Value, ThrowingEq> Equal;
typedef std::__hash_table_impl<std::__hash_value_type<int, int>, Hasher, Equal,
                               std::allocator<Value> >
    Table;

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
