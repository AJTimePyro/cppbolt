#include <cstdio>
#include <memory>
#include <type_traits>
#include <utility>

// Minimal allocator: only value_type, allocate, deallocate.
struct Minimal {
    typedef int value_type;
    int tag;
    Minimal(int t = 0) : tag(t) {}
    template <class U> struct rebind { typedef Minimal other; };
    int* allocate(size_t n) { return static_cast<int*>(operator new(n * sizeof(int))); }
    void deallocate(int* p, size_t) { operator delete(p); }
    bool operator==(const Minimal& o) const { return tag == o.tag; }
    bool operator!=(const Minimal& o) const { return tag != o.tag; }
};

struct Hooked {
    typedef int value_type;
    typedef int* pointer;
    typedef const int* const_pointer;
    typedef void* void_pointer;
    typedef const void* const_void_pointer;
    typedef size_t size_type;
    typedef ptrdiff_t difference_type;
    typedef std::true_type propagate_on_container_copy_assignment;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::true_type propagate_on_container_swap;
    typedef std::false_type is_always_equal;
    int tag;
    int constructs, destroys, hints;
    Hooked(int t = 0) : tag(t), constructs(0), destroys(0), hints(0) {}
    template <class U> struct rebind { typedef Hooked other; };
    pointer allocate(size_type n) { return static_cast<pointer>(operator new(n * sizeof(int))); }
    pointer allocate(size_type n, const_void_pointer) { hints++; return allocate(n); }
    void deallocate(pointer p, size_type) { operator delete(p); }
    size_type max_size() const { return 128; }
    Hooked select_on_container_copy_construction() const { return Hooked(tag + 10); }
    template <class U, class... Args> void construct(U* p, Args&&... args) { constructs++; new ((void*)p) U(static_cast<Args&&>(args)...); }
    template <class U> void destroy(U* p) { destroys++; p->~U(); }
    bool operator==(const Hooked& o) const { return tag == o.tag; }
    bool operator!=(const Hooked& o) const { return tag != o.tag; }
};

struct MoveOnly {
    int v;
    explicit MoveOnly(int x) : v(x) {}
    MoveOnly(MoveOnly&& o) : v(o.v) { o.v = -1; }
    MoveOnly(const MoveOnly&) = delete;
};

static_assert(std::is_same<std::allocator<int>::value_type, int>::value, "value");
static_assert(std::is_same<std::allocator<int>::pointer, int*>::value, "pointer");
static_assert(std::is_same<std::allocator<int>::const_pointer, const int*>::value, "const_pointer");
static_assert(std::is_same<std::allocator<int>::reference, int&>::value, "reference");
static_assert(std::is_same<std::allocator<int>::const_reference, const int&>::value, "const_reference");
static_assert(std::is_same<std::allocator<int>::rebind<double>::other, std::allocator<double> >::value, "rebind");
static_assert(std::is_same<std::allocator_traits<Minimal>::pointer, int*>::value, "minimal pointer");
static_assert(std::is_same<std::allocator_traits<Minimal>::const_pointer, const int*>::value, "minimal const pointer");
static_assert(std::is_same<std::allocator_traits<Minimal>::void_pointer, void*>::value, "minimal void pointer");
static_assert(std::is_same<std::allocator_traits<Minimal>::const_void_pointer, const void*>::value, "minimal const void pointer");
static_assert(std::is_same<std::allocator_traits<Minimal>::difference_type, ptrdiff_t>::value, "minimal difference");
static_assert(std::is_same<std::allocator_traits<Minimal>::size_type, size_t>::value, "minimal size");
static_assert(std::is_same<std::allocator_traits<Minimal>::rebind_alloc<double>, Minimal>::value, "minimal rebind");
static_assert(std::is_same<std::allocator_traits<Minimal>::rebind_traits<double>, std::allocator_traits<Minimal> >::value, "minimal rebind traits");
static_assert(std::is_same<std::allocator_traits<Minimal>::is_always_equal, std::false_type>::value, "minimal always equal");
static_assert(std::is_same<std::allocator_traits<Minimal>::propagate_on_container_copy_assignment, std::false_type>::value, "pocca fallback");
static_assert(std::is_same<std::allocator_traits<Hooked>::pointer, int*>::value, "hooked pointer");
static_assert(std::is_same<std::allocator_traits<Hooked>::propagate_on_container_swap, std::true_type>::value, "pocs member");
static_assert(std::is_same<std::allocator_traits<Hooked>::is_always_equal, std::false_type>::value, "always member");

struct EmptyAlloc {
    typedef int value_type;
    int* allocate(size_t n) { return static_cast<int*>(operator new(n * sizeof(int))); }
    void deallocate(int* p, size_t) { operator delete(p); }
};
static_assert(std::allocator_traits<EmptyAlloc>::is_always_equal::value, "empty allocator always equal");
static_assert(std::is_same<std::allocator<void>::pointer, void*>::value, "allocator<void> pointer");
static_assert(std::is_same<std::allocator<void>::rebind<int>::other, std::allocator<int> >::value, "allocator<void> rebind");

typedef std::allocator_traits<Minimal> MT;
typedef std::allocator_traits<Hooked> HT;

int main() {
    std::allocator<int> a;
    int* p = a.allocate(2);
    a.construct(p, 7);
    std::printf("alloc=%d addr=%d max=%d eq=%d\n", p[0], a.address(p[0]) == p ? 1 : 0,
                a.max_size() > 0 ? 1 : 0, (int)(a == std::allocator<double>()));
    a.destroy(p);
    a.deallocate(p, 2);

    Minimal m(3);
    int* q = MT::allocate(m, 1);
    MT::construct(m, q, 11);
    MT::destroy(m, q);
    std::printf("minimal=%d max=%d soccc=%d\n", *q,
                MT::max_size(m) == static_cast<size_t>(-1) / sizeof(int) ? 1 : 0,
                MT::select_on_container_copy_construction(m).tag);
    MT::deallocate(m, q, 1);

    Hooked h(4);
    int* r = HT::allocate(h, 1, (const void*)0);
    HT::construct(h, r, 13);
    HT::destroy(h, r);
    std::printf("hooked=%d hints=%d constructs=%d destroys=%d soccc=%d\n", *r, h.hints,
                h.constructs, h.destroys, HT::select_on_container_copy_construction(h).tag);
    HT::deallocate(h, r, 1);

    std::allocator<MoveOnly> mo;
    MoveOnly* mp = mo.allocate(1);
    mo.construct(mp, MoveOnly(21));
    std::printf("move=%d\n", mp->v);
    mo.destroy(mp);
    mo.deallocate(mp, 1);
}
