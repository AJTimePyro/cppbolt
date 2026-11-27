#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

static int allocations = 0;
static int deallocations = 0;

struct AllTraits {
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::false_type propagate_on_container_swap;
};

template <class T>
struct CountingAlloc : AllTraits {
    typedef T value_type;
    int id;
    explicit CountingAlloc(int i = 0) : id(i) {}
    CountingAlloc(const CountingAlloc& o) : id(o.id) {}
    template <class U> CountingAlloc(const CountingAlloc<U>& o) : id(o.id) {}
    template <class U> struct rebind { typedef CountingAlloc<U> other; };
    T* allocate(size_t n) {
        ++allocations;
        return static_cast<T*>(::operator new(n * sizeof(T)));
    }
    void deallocate(T* p, size_t) {
        ++deallocations;
        ::operator delete(p);
    }
    size_t max_size() const { return 1024; }
    bool operator==(const CountingAlloc& o) const { return id == o.id; }
    bool operator!=(const CountingAlloc& o) const { return id != o.id; }
};

int main() {
    using A = CountingAlloc<bool>;
    A a(1);
    std::vector<bool, A> v(a);
    v.push_back(true);
    v.push_back(false);
    std::printf("size=%d bit=%d\n", (int)v.size(), v[0] ? 1 : 0);
    std::printf("allocs=%d\n", allocations > 0 ? 1 : 0);
}
