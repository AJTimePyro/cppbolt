#include <cstdio>
#include <cstdlib>
#include <vector>

static int allocs = 0;
static int deallocs = 0;
static int copies = 0;
static int moves = 0;

template <class T>
struct TrackAlloc {
    typedef T value_type;
    typedef size_t size_type;
    typedef ptrdiff_t difference_type;
    typedef T* pointer;
    typedef const T* const_pointer;
    typedef T& reference;
    typedef const T& const_reference;
    typedef std::true_type propagate_on_container_move_assignment;
    typedef std::true_type propagate_on_container_swap;
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::false_type is_always_equal;
    TrackAlloc() {}
    template <class U> TrackAlloc(const TrackAlloc<U>&) {}
    pointer allocate(size_type n) { ++allocs; return static_cast<pointer>(std::malloc(n * sizeof(T))); }
    void deallocate(pointer p, size_type) { ++deallocs; std::free(p); }
    size_type max_size() const { size_type m = 0; --m; return m / sizeof(T); }
    template <class U> struct rebind { typedef TrackAlloc<U> other; };
};
template <class T>
bool operator==(const TrackAlloc<T>&, const TrackAlloc<T>&) { return true; }
template <class T>
bool operator!=(const TrackAlloc<T>&, const TrackAlloc<T>&) { return false; }

struct Item {
    int v;
    Item(int x = 0) : v(x) {}
    Item(const Item& o) : v(o.v) { ++copies; }
    Item(Item&& o) : v(o.v) { ++moves; }
    Item& operator=(const Item& o) { v = o.v; ++copies; return *this; }
    Item& operator=(Item&& o) { v = o.v; ++moves; return *this; }
};

int main() {
    {
        std::vector<int, TrackAlloc<int> > v;
        v.reserve(8);
        int* p = v.data();
        int a0 = allocs;
        v.insert(v.begin(), 5);
        bool in_cap = v.data() == p && allocs == a0;
        v.erase(v.begin());
        bool erase_ok = v.data() == p && v.size() == 0 && allocs == a0;
        v.clear();
        bool clear_ok = v.data() == p && deallocs == 0;
        std::printf("mod=%d%d%d\n", in_cap, erase_ok, clear_ok);
    }
    {
        std::vector<int, TrackAlloc<int> > v;
        v.reserve(4);
        v.push_back(1); v.push_back(2);
        int* p = v.data();
        std::vector<int, TrackAlloc<int> > w(static_cast<TrackAlloc<int>&&>(v.get_allocator()));
        w.push_back(3);
        int a0 = allocs;
        std::vector<int, TrackAlloc<int> > m(static_cast<std::vector<int, TrackAlloc<int> >&&>(w));
        bool moved = m.size() == 1 && m[0] == 3 && allocs == a0;
        int b0 = allocs;
        m.swap(w);
        bool swapped = allocs == b0 && w.size() == 1 && m.size() == 0;
        std::printf("move=%d%d\n", moved, swapped);
        (void)p;
    }
    {
        std::vector<Item, TrackAlloc<Item> > v;
        v.reserve(4);
        v.push_back(Item(1));
        v.push_back(Item(2));
        int before = copies;
        v.resize(3, v[0]);
        bool alias = v.size() == 3 && v[2].v == 1 && copies == before;
        std::printf("alias=%d\n", alias);
    }
    return 0;
}
