#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

struct AllTraits {
    typedef std::true_type propagate_on_container_copy_assignment;
    typedef std::true_type propagate_on_container_move_assignment;
    typedef std::true_type propagate_on_container_swap;
};

template <class T>
struct StateAlloc : AllTraits {
    typedef T value_type;
    int id;
    explicit StateAlloc(int i = 0) : id(i) {}
    StateAlloc(const StateAlloc& o) : id(o.id) {}
    template <class U> StateAlloc(const StateAlloc<U>& o) : id(o.id) {}
    template <class U> struct rebind { typedef StateAlloc<U> other; };
    T* allocate(size_t n) { return static_cast<T*>(::operator new(n * sizeof(T))); }
    void deallocate(T* p, size_t) { ::operator delete(p); }
    size_t max_size() const { return 1024; }
    StateAlloc select_on_container_copy_construction() const { return StateAlloc(id + 10); }
    bool operator==(const StateAlloc& o) const { return id == o.id; }
    bool operator!=(const StateAlloc& o) const { return id != o.id; }
};

int main() {
    using A = StateAlloc<bool>;
    A a(7);
    std::vector<bool, A> v(a);
    v.push_back(true);
    std::printf("get=%d\n", v.get_allocator().id);
    std::vector<bool, A> w(v);
    std::printf("soccc=%d\n", w.get_allocator().id);
    std::vector<bool, A> x(v, A(9));
    std::printf("extended=%d\n", x.get_allocator().id);
    swap(x, w);
    std::printf("swapped=%d %d\n", x.get_allocator().id, w.get_allocator().id);
}
