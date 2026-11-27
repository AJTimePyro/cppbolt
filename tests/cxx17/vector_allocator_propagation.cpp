#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

static int dealloc_by[8] = {0};
static int move_assigns = 0;
static int adl_swaps = 0;

struct CopyTraits {
    typedef std::true_type propagate_on_container_copy_assignment;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::false_type propagate_on_container_swap;
};
struct MoveTraits {
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::true_type propagate_on_container_move_assignment;
    typedef std::false_type propagate_on_container_swap;
};
struct SwapTraits {
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::true_type propagate_on_container_swap;
};
struct NoTraits {
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::false_type propagate_on_container_swap;
};
struct AllTraits {
    typedef std::true_type propagate_on_container_copy_assignment;
    typedef std::true_type propagate_on_container_move_assignment;
    typedef std::true_type propagate_on_container_swap;
};

template <class T, class Tr>
struct TrackAlloc : Tr {
    typedef T value_type;
    typedef std::false_type is_always_equal;
    int id;
    explicit TrackAlloc(int i = 0) : id(i) {}
    TrackAlloc(const TrackAlloc& o) : id(o.id) {}
    template <class U> struct rebind { typedef TrackAlloc<U, Tr> other; };
    T* allocate(size_t n) { return static_cast<T*>(::operator new(n * sizeof(T))); }
    void deallocate(T* p, size_t) {
        ++dealloc_by[id];
        ::operator delete(p);
    }
    size_t max_size() const { return 1024; }
    TrackAlloc& operator=(const TrackAlloc& o) { id = o.id; return *this; }
    TrackAlloc& operator=(TrackAlloc&& o) {
        ++move_assigns;
        id = o.id;
        return *this;
    }
    bool operator==(const TrackAlloc& o) const { return id == o.id; }
    bool operator!=(const TrackAlloc& o) const { return id != o.id; }
    friend void swap(TrackAlloc& a, TrackAlloc& b) {
        ++adl_swaps;
        int t = a.id;
        a.id = b.id;
        b.id = t;
    }
};

template <class T, class Tr>
struct NoSwapAlloc : Tr {
    typedef T value_type;
    typedef std::false_type is_always_equal;
    int id;
    explicit NoSwapAlloc(int i = 0) : id(i) {}
    NoSwapAlloc(const NoSwapAlloc& o) : id(o.id) {}
    template <class U> struct rebind { typedef NoSwapAlloc<U, Tr> other; };
    T* allocate(size_t n) { return static_cast<T*>(::operator new(n * sizeof(T))); }
    void deallocate(T* p, size_t) { ::operator delete(p); }
    size_t max_size() const { return 1024; }
    NoSwapAlloc& operator=(const NoSwapAlloc& o) { id = o.id; return *this; }
    NoSwapAlloc& operator=(NoSwapAlloc&& o) { ++move_assigns; id = o.id; return *this; }
    bool operator==(const NoSwapAlloc& o) const { return id == o.id; }
    bool operator!=(const NoSwapAlloc& o) const { return id != o.id; }
};

struct MoveOnly {
    int v;
    explicit MoveOnly(int x) : v(x) {}
    MoveOnly(MoveOnly&& o) : v(o.v) { o.v = -1; }
    MoveOnly(const MoveOnly&) = delete;
    MoveOnly& operator=(MoveOnly&& o) { v = o.v; o.v = -1; return *this; }
    MoveOnly& operator=(const MoveOnly&) = delete;
};

int main() {
    {
        using A = TrackAlloc<int, CopyTraits>;
        std::vector<int, A> a(A(1)), b(A(2));
        a.push_back(7);
        b.push_back(6);
        b = a;
        std::printf("copy=%d %d\n", b.get_allocator().id, dealloc_by[2] > 0 ? 1 : 0);
    }
    {
        using A = TrackAlloc<int, MoveTraits>;
        std::vector<int, A> a(A(3)), b(A(4));
        a.push_back(8);
        b.push_back(9);
        int before = move_assigns;
        b = std::move(a);
        std::printf("move=%d %d %d\n", b.get_allocator().id, (int)b[0],
                    move_assigns > before ? 1 : 0);
    }
    {
        using A = TrackAlloc<int, SwapTraits>;
        std::vector<int, A> a(A(5)), b(A(6));
        a.push_back(9);
        int before = adl_swaps;
        swap(a, b);
        std::printf("swap=%d %d %d %d\n", a.get_allocator().id, b.get_allocator().id,
                    (int)b[0], adl_swaps > before ? 1 : 0);
    }
    {
        using A = NoSwapAlloc<MoveOnly, NoTraits>;
        std::vector<MoveOnly, A> a(A(7)), b(A(8));
        a.emplace_back(11);
        b = std::move(a);
        std::printf("moveonly=%d %d %d\n", b.get_allocator().id, b[0].v, (int)a.size());
    }
    {
        using A = TrackAlloc<int, AllTraits>;
        std::vector<int, A> a(A(1));
        a.push_back(3);
        a = a;
        std::printf("self=%d %d\n", a.get_allocator().id, (int)a[0]);
    }
}
