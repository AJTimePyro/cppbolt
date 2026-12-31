#include <bitset>
#include <cstdio>

// Regression: deref/subscript proxy temporaries returned by value must be
// freed at end of full-expression. Leaking them exhausts the wasm heap
// after ~16M derefs, corrupting later results.
template <std::size_t N>
static void probe_temps() {
    std::bitset<N> all;
    all.flip();
    // Array elements copy-initialized from temporaries (name matching
    // across qualified/short spellings) plus direct copy-init.
    const std::bitset<N> cases[2] = {std::bitset<N>(), all};
    std::bitset<N> copy = std::bitset<N>();
    std::printf("N=%zu c0=%zu c1=%zu copy=%zu\n", N, cases[0].count(), cases[1].count(), copy.count());
}

int main() {
    std::bitset<1000> v;
    v.set();
    for (long i = 0; i < 20000; ++i) (void)v.count();
    v.reset();
    v.set();
    std::printf("after_count_loop count=%zu test500=%d\n", v.count(), (int)v.test(500));
    for (long i = 0; i < 20000; ++i) v[i % 1000] = false;
    std::printf("after_subscript_loop count=%zu\n", v.count());
    probe_temps<0>();
    probe_temps<8>();
    probe_temps<1000>();
    return 0;
}
