#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

template <bool Propagate>
struct TestAlloc {
    typedef int value_type;
    template <class U>
    struct rebind { typedef TestAlloc other; };
    typedef typename std::conditional<Propagate, std::true_type, std::false_type>::type trait;
    typedef trait propagate_on_container_move_assignment;
    typedef trait propagate_on_container_swap;
    typedef trait is_always_equal;
    TestAlloc() noexcept {}
    int* allocate(size_t n) { return static_cast<int*>(::operator new(n * sizeof(int))); }
    void deallocate(int* p, size_t) { ::operator delete(p); }
    bool operator==(const TestAlloc&) const { return Propagate; }
    bool operator!=(const TestAlloc& o) const { return !(*this == o); }
};

typedef std::vector<int, TestAlloc<false> > Bad;
typedef std::vector<int, TestAlloc<true> > Good;
Bad bad_a, bad_b;
Good good_a, good_b;

int main() {
    std::printf("bad=%d%d%d\n", (int)noexcept(bad_a.swap(bad_b)),
                (int)noexcept(std::swap(bad_a, bad_b)),
                (int)noexcept(bad_a = static_cast<Bad&&>(bad_b)));
    std::printf("good=%d%d%d\n", (int)noexcept(good_a.swap(good_b)),
                (int)noexcept(std::swap(good_a, good_b)),
                (int)noexcept(good_a = static_cast<Good&&>(good_b)));
}
