#include <cstddef>
#include <cstdio>
#include <functional>
#include <memory>
#include <new>
#include <type_traits>
#include <unordered_set>
#include <utility>

static int g_construct_count = 0;
static int g_destroy_count = 0;
static int g_alloc_count = 0;

template <class T, bool POCCA, bool POCMA, bool POCS, bool SOCCC_RESET>
struct StatefulAlloc {
    typedef T value_type;
    typedef std::integral_constant<bool, POCCA> propagate_on_container_copy_assignment;
    typedef std::integral_constant<bool, POCMA> propagate_on_container_move_assignment;
    typedef std::integral_constant<bool, POCS> propagate_on_container_swap;
    typedef std::false_type is_always_equal;
    template <class U>
    struct rebind {
        typedef StatefulAlloc<U, POCCA, POCMA, POCS, SOCCC_RESET> other;
    };

    int id;
    // Not explicit: clang++ copy-initializes the allocator inside libstdc++'s
    // hashtable and rejects an explicit constructor there; g++ accepts either.
    StatefulAlloc(int i = 0) : id(i) {}
    template <class U>
    StatefulAlloc(const StatefulAlloc<U, POCCA, POCMA, POCS, SOCCC_RESET>& o) : id(o.id) {}

    T* allocate(std::size_t n) {
        ++g_alloc_count;
        return static_cast<T*>(::operator new(n * sizeof(T)));
    }
    void deallocate(T* p, std::size_t) {
        --g_alloc_count;
        ::operator delete(p);
    }
    template <class U, class... Args>
    void construct(U* p, Args&&... args) {
        ++g_construct_count;
        ::new (static_cast<void*>(p)) U(std::forward<Args>(args)...);
    }
    template <class U>
    void destroy(U* p) {
        ++g_destroy_count;
        p->~U();
    }
    StatefulAlloc select_on_container_copy_construction() const {
        return SOCCC_RESET ? StatefulAlloc(99) : *this;
    }
    template <class U>
    bool operator==(const StatefulAlloc<U, POCCA, POCMA, POCS, SOCCC_RESET>& o) const {
        return id == o.id;
    }
    template <class U>
    bool operator!=(const StatefulAlloc<U, POCCA, POCMA, POCS, SOCCC_RESET>& o) const {
        return id != o.id;
    }
};

struct ThrowingHash {
    ThrowingHash() noexcept(false) {}
    ThrowingHash(const ThrowingHash&) noexcept(false) {}
    ThrowingHash(ThrowingHash&&) noexcept(false) {}
    ThrowingHash& operator=(const ThrowingHash&) noexcept(false) { return *this; }
    ThrowingHash& operator=(ThrowingHash&&) noexcept(false) { return *this; }
    std::size_t operator()(int x) const { return static_cast<std::size_t>(x); }
};

void swap(ThrowingHash&, ThrowingHash&) noexcept(false) {}

struct ThrowingEq {
    ThrowingEq() noexcept(false) {}
    ThrowingEq(const ThrowingEq&) noexcept(false) {}
    ThrowingEq(ThrowingEq&&) noexcept(false) {}
    ThrowingEq& operator=(const ThrowingEq&) noexcept(false) { return *this; }
    ThrowingEq& operator=(ThrowingEq&&) noexcept(false) { return *this; }
    bool operator()(int a, int b) const { return a == b; }
};

void swap(ThrowingEq&, ThrowingEq&) noexcept(false) {}

int main() {
    typedef std::unordered_set<int> DefaultSet;
    typedef std::unordered_multiset<int> DefaultMSet;
    typedef std::unordered_set<int, ThrowingHash, ThrowingEq> ThrowingSet;
    typedef std::unordered_set<int, std::hash<int>, std::equal_to<int>,
                               StatefulAlloc<int, true, true, true, false> > NonEqAllocSet;

    DefaultSet ds1, ds2;
    DefaultMSet dms1, dms2;
    ThrowingSet ts1, ts2;
    NonEqAllocSet ns1, ns2;
    using std::swap;
    std::printf("noexcept_def=%d %d %d %d %d\n",
                (int)std::is_nothrow_default_constructible<DefaultSet>::value,
                (int)std::is_nothrow_move_constructible<DefaultSet>::value,
                (int)std::is_nothrow_move_assignable<DefaultSet>::value,
                (int)noexcept(ds1.swap(ds2)),
                (int)noexcept(swap(ds1, ds2)));
    std::printf("noexcept_mdef=%d %d %d %d\n",
                (int)std::is_nothrow_default_constructible<DefaultMSet>::value,
                (int)std::is_nothrow_move_constructible<DefaultMSet>::value,
                (int)std::is_nothrow_move_assignable<DefaultMSet>::value,
                (int)noexcept(dms1.swap(dms2)));
    std::printf("noexcept_throw=%d %d %d %d %d %d\n",
                (int)std::is_nothrow_default_constructible<ThrowingSet>::value,
                (int)std::is_nothrow_move_constructible<ThrowingSet>::value,
                (int)std::is_nothrow_move_assignable<ThrowingSet>::value,
                (int)noexcept(ts1.swap(ts2)),
                (int)noexcept(swap(ts1, ts2)),
                (int)noexcept(ns1.swap(ns2)));

    // Stateful POCCA/POCMA/POCS/SOCCC + construct/destroy balance
    {
        typedef StatefulAlloc<int, true, true, true, true> PropAlloc;
        typedef std::unordered_set<int, std::hash<int>, std::equal_to<int>, PropAlloc> PropSet;
        PropSet a({1, 2, 3}, 0, std::hash<int>(), std::equal_to<int>(), PropAlloc(1));
        PropSet b({4, 5}, 0, std::hash<int>(), std::equal_to<int>(), PropAlloc(2));

        PropSet soccc(a);
        int soccc_ok = (int)(soccc.get_allocator().id == 99 && soccc.size() == 3);

        b = a;
        int pocca_ok = (int)(b.get_allocator().id == 1 && b.size() == 3);

        PropSet c({6}, 0, std::hash<int>(), std::equal_to<int>(), PropAlloc(3));
        c.swap(a);
        int pocs_ok = (int)(c.get_allocator().id == 1 && a.get_allocator().id == 3 &&
                            c.size() == 3 && a.size() == 1);

        PropSet d({7}, 0, std::hash<int>(), std::equal_to<int>(), PropAlloc(4));
        d = static_cast<PropSet&&>(c);
        int pocma_ok = (int)(d.get_allocator().id == 1 && d.size() == 3 && c.empty());

        std::printf("prop=%d %d %d %d\n", soccc_ok, pocca_ok, pocs_ok, pocma_ok);
    }
    {
        typedef StatefulAlloc<int, false, false, false, false> StickyAlloc;
        typedef std::unordered_set<int, std::hash<int>, std::equal_to<int>, StickyAlloc> StickySet;
        StickySet a({10, 20}, 0, std::hash<int>(), std::equal_to<int>(), StickyAlloc(5));
        StickySet b({30}, 0, std::hash<int>(), std::equal_to<int>(), StickyAlloc(6));

        b = a;
        int nopocca_ok = (int)(b.get_allocator().id == 6 && b.size() == 2 && b.count(20) == 1);

        StickySet c({40, 50}, 0, std::hash<int>(), std::equal_to<int>(), StickyAlloc(7));
        c = static_cast<StickySet&&>(a);
        int nopocma_ok = (int)(c.get_allocator().id == 7 && c.size() == 2 &&
                               c.count(10) == 1 && c.count(20) == 1 && a.empty());

        std::printf("sticky=%d %d\n", nopocca_ok, nopocma_ok);
    }
    std::printf("balances=%d %d\n",
                (int)(g_construct_count > 0 && g_construct_count == g_destroy_count),
                (int)(g_alloc_count == 0));
    return 0;
}
