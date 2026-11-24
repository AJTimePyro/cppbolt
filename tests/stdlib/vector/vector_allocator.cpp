#include <cstdio>
#include <vector>
#include <type_traits>
#include <cstdlib>

// A stateful allocator with all propagation traits disabled.
struct TestAlloc {
    typedef int value_type;
    typedef size_t size_type;
    typedef ptrdiff_t difference_type;
    typedef int* pointer;
    typedef const int* const_pointer;
    typedef int& reference;
    typedef const int& const_reference;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::false_type propagate_on_container_swap;
    typedef std::false_type is_always_equal;

    int id;
    explicit TestAlloc(int i = 0) : id(i) {}
    TestAlloc(const TestAlloc& o) : id(o.id) {}

    pointer allocate(size_type n) { return (int*)malloc(n * sizeof(int)); }
    void deallocate(pointer p, size_type) { free(p); }
    size_type max_size() const {
        size_type m = 0;
        --m;
        return m / sizeof(int);
    }
    template <class U> struct rebind { typedef TestAlloc other; };
};

bool operator==(const TestAlloc& a, const TestAlloc& b) { return a.id == b.id; }
bool operator!=(const TestAlloc& a, const TestAlloc& b) { return !(a == b); }

int main() {
    TestAlloc a(7);
    std::vector<int, TestAlloc> v(a);
    v.push_back(1);
    v.push_back(2);
    printf("a id=%d size=%d %d %d\n", v.get_allocator().id, (int)v.size(), v[0], v[1]);

    std::vector<int, TestAlloc> w(v, TestAlloc(9));
    printf("copy-alloc id=%d size=%d first=%d\n", w.get_allocator().id, (int)w.size(), w[0]);

    std::vector<int, TestAlloc> x(TestAlloc(3));
    x = w;
    printf("copy-assign id=%d size=%d\n", x.get_allocator().id, (int)x.size());

    std::vector<int, TestAlloc> p(TestAlloc(5));
    std::vector<int, TestAlloc> q(TestAlloc(5));
    p.push_back(4);
    q.push_back(8);
    p.swap(q);
    printf("swap ids=%d %d values=%d %d\n", p.get_allocator().id, q.get_allocator().id, p[0], q[0]);
    return 0;
}
