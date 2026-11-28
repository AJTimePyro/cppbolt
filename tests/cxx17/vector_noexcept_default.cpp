#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

struct GoodAlloc {
    typedef int value_type;
    template <class U>
    struct rebind { typedef GoodAlloc other; };
    GoodAlloc() noexcept {}
    int* allocate(size_t n) { return static_cast<int*>(::operator new(n * sizeof(int))); }
    void deallocate(int* p, size_t) { ::operator delete(p); }
    bool operator==(const GoodAlloc&) const { return true; }
};

struct ThrowingAlloc {
    typedef int value_type;
    template <class U>
    struct rebind { typedef ThrowingAlloc other; };
    ThrowingAlloc() noexcept(false) {}
    int* allocate(size_t n) { return static_cast<int*>(::operator new(n * sizeof(int))); }
    void deallocate(int* p, size_t) { ::operator delete(p); }
    bool operator==(const ThrowingAlloc&) const { return true; }
};

typedef std::vector<int, GoodAlloc> GoodVector;
typedef std::vector<int, ThrowingAlloc> ThrowingVector;

static_assert(noexcept(GoodVector()), "nothrow allocator gives a nothrow vector");
static_assert(!noexcept(ThrowingVector()), "throwing allocator gives a throwing vector");
static_assert(noexcept(GoodVector(static_cast<GoodVector&&>(std::declval<GoodVector&>()))),
              "vector move construction is noexcept");
static_assert(noexcept(std::declval<GoodVector&>().begin()), "declval does not throw");

int main() {
    std::printf("noexcept=%d%d\n", (int)noexcept(GoodVector()), (int)noexcept(ThrowingVector()));
}
