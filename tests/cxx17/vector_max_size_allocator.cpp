#include <cstdio>
#include <cstdlib>
#include <vector>

template <class T, size_t Lim>
struct LimitedAlloc {
    typedef T value_type;
    typedef size_t size_type;
    typedef ptrdiff_t difference_type;
    typedef T* pointer;
    typedef const T* const_pointer;
    typedef T& reference;
    typedef const T& const_reference;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::false_type propagate_on_container_swap;
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::false_type is_always_equal;
    LimitedAlloc() {}
    template <class U> LimitedAlloc(const LimitedAlloc<U, Lim>&) {}
    pointer allocate(size_type n) { return static_cast<pointer>(std::malloc(n * sizeof(T))); }
    void deallocate(pointer p, size_type) { std::free(p); }
    size_type max_size() const { return Lim; }
    template <class U> struct rebind { typedef LimitedAlloc<U, Lim> other; };
};
template <class T, size_t L>
bool operator==(const LimitedAlloc<T, L>&, const LimitedAlloc<T, L>&) { return true; }
template <class T, size_t L>
bool operator!=(const LimitedAlloc<T, L>&, const LimitedAlloc<T, L>&) { return false; }

int main() {
    std::vector<int, LimitedAlloc<int, 3> > a;
    std::vector<bool, LimitedAlloc<bool, 3> > b;
    bool positive = a.max_size() > 0 && b.max_size() > 0;

    bool ok = true;
    try {
        b.reserve(8);
        b.push_back(true);
        b.resize(16, false);
        b.assign(16, true);
        b.insert(b.begin() + 2, false);
        for (int i = 0; i < 6; ++i) b.push_back((i & 1) != 0);
        ok = b.size() == 23 && (bool)b[0] == true && (bool)b[2] == false;
    } catch (...) {
        ok = false;
    }
    bool too_big = false;
    try { b.reserve(b.max_size() + 1); } catch (...) { too_big = true; }

    std::printf("maxsize=%d%d%d\n", positive, ok, too_big ? 1 : 0);
    return 0;
}
