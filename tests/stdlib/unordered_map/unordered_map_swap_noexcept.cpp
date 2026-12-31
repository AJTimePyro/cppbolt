#include <cstddef>
#include <cstdio>
#include <functional>
#include <memory>
#include <unordered_map>
#include <utility>

struct ThrowingHash {
    std::size_t operator()(int x) const noexcept(false) { return (std::size_t)x; }
};

void swap(ThrowingHash&, ThrowingHash&) noexcept(false) {}

template <class T, bool POCS, bool IAE>
struct SwapAlloc {
    typedef T value_type;
    typedef std::integral_constant<bool, POCS> propagate_on_container_swap;
    typedef std::integral_constant<bool, IAE> is_always_equal;
    template <class U>
    struct rebind {
        typedef SwapAlloc<U, POCS, IAE> other;
    };
    SwapAlloc() {}
    template <class U>
    SwapAlloc(const SwapAlloc<U, POCS, IAE>&) {}
    T* allocate(std::size_t n) { return static_cast<T*>(::operator new(n * sizeof(T))); }
    void deallocate(T* p, std::size_t) { ::operator delete(p); }
    template <class U, class... Args>
    void construct(U* p, Args&&... args) {
        ::new (static_cast<void*>(p)) U(std::forward<Args>(args)...);
    }
    template <class U>
    void destroy(U* p) {
        p->~U();
    }
    template <class U>
    bool operator==(const SwapAlloc<U, POCS, IAE>&) const {
        return true;
    }
    template <class U>
    bool operator!=(const SwapAlloc<U, POCS, IAE>&) const {
        return false;
    }
};

int main() {
    typedef std::unordered_map<int, int> Map;
    typedef std::unordered_map<int, int, ThrowingHash> ThrowMap;
    typedef std::unordered_map<int, int, std::hash<int>, std::equal_to<int>,
                               SwapAlloc<std::pair<const int, int>, false, false>>
        NonPocsMap;
    typedef std::unordered_multimap<int, int, ThrowingHash> ThrowMMap;
    typedef std::unordered_multimap<int, int, std::hash<int>, std::equal_to<int>,
                                    SwapAlloc<std::pair<const int, int>, false, false>>
        NonPocsMMap;

    Map d1, d2;
    ThrowMap t1, t2;
    NonPocsMap n1, n2;
    ThrowMMap tm1, tm2;
    NonPocsMMap nm1, nm2;
    using std::swap;
    std::printf("map=%d %d %d %d\n", (int)noexcept(d1.swap(d2)), (int)noexcept(t1.swap(t2)),
                (int)noexcept(n1.swap(n2)), (int)noexcept(swap(t1, t2)));
    std::printf("mmap=%d %d\n", (int)noexcept(tm1.swap(tm2)), (int)noexcept(nm1.swap(nm2)));

    Map a;
    a[1] = 10;
    Map b;
    b[2] = 20;
    a.swap(b);
    std::printf("swap=%d %d %d %d\n", (int)a.size(), a[2], (int)b.size(), b[1]);
    return 0;
}
