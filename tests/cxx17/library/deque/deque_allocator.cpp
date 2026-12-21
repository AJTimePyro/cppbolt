#include <cstdio>
#include <deque>
#include <type_traits>

template <class T, bool CC, bool MA, bool SW>
struct TestAlloc {
    typedef T value_type;
    typedef std::integral_constant<bool, CC> propagate_on_container_copy_assignment;
    typedef std::integral_constant<bool, MA> propagate_on_container_move_assignment;
    typedef std::integral_constant<bool, SW> propagate_on_container_swap;
    typedef std::false_type is_always_equal;
    int* id;
    explicit TestAlloc(int* i = nullptr) : id(i) {}
    template <class U> TestAlloc(const TestAlloc<U, CC, MA, SW>& o) : id(o.id) {}
    template <class U> struct rebind { typedef TestAlloc<U, CC, MA, SW> other; };
    T* allocate(size_t n) { return std::allocator<T>().allocate(n); }
    void deallocate(T* p, size_t n) { std::allocator<T>().deallocate(p, n); }
    TestAlloc select_on_container_copy_construction() const { return TestAlloc(id); }
    bool operator==(const TestAlloc& o) const { return id == o.id; }
    bool operator!=(const TestAlloc& o) const { return id != o.id; }
};

int main() {
    int failures = 0;
    int id1 = 1, id2 = 2;

    {
        using A = TestAlloc<int, true, true, true>;
        A al1(&id1), al2(&id2);
        std::deque<int, A> a(al1);
        a.push_back(11);
        a.push_back(22);
        std::deque<int, A> b(al2);
        b.push_back(99);
        b = a;
        if (b.get_allocator().id != &id1 || b.size() != 2 || b[1] != 22) ++failures;
        std::deque<int, A> c(al2);
        c = static_cast<std::deque<int, A>&&>(b);
        if (c.get_allocator().id != &id1 || c.size() != 2 || c[0] != 11) ++failures;
        std::deque<int, A> d(al2);
        d.push_back(7);
        c.swap(d);
        if (c.get_allocator().id != &id2 || d.get_allocator().id != &id1) ++failures;
        if (c[0] != 7 || d[0] != 11) ++failures;
    }

    {
        using A = TestAlloc<int, false, false, false>;
        A al1(&id1), al2(&id2);
        std::deque<int, A> a(al1);
        a.push_back(5);
        std::deque<int, A> b(al2);
        b = a;
        if (b.get_allocator().id != &id2 || b.size() != 1 || b[0] != 5) ++failures;
        std::deque<int, A> c(al2);
        c = static_cast<std::deque<int, A>&&>(a);
        if (c.get_allocator().id != &id2 || c.size() != 1 || c[0] != 5) ++failures;
    }

    // select_on_container_copy_construction is consulted by the copy ctor.
    {
        using A = TestAlloc<int, false, false, false>;
        A al1(&id1);
        std::deque<int, A> a(al1);
        a.push_back(3);
        std::deque<int, A> b(a);
        if (b.get_allocator().id != &id1 || b[0] != 3) ++failures;
    }

    std::printf("deque_allocator=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
