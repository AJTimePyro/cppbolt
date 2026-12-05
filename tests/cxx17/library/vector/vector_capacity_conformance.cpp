#include <cstdio>
#include <cstdlib>
#include <vector>

static int allocs = 0;
static int deallocs = 0;
static int ctors = 0;
static int dtors = 0;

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
    pointer allocate(size_type n) {
        ++allocs;
        return static_cast<pointer>(std::malloc(n * sizeof(T)));
    }
    void deallocate(pointer p, size_type) {
        ++deallocs;
        std::free(p);
    }
    size_type max_size() const {
        size_type m = 0;
        --m;
        return m / sizeof(T);
    }
    template <class U> struct rebind { typedef TrackAlloc<U> other; };
};
template <class T>
bool operator==(const TrackAlloc<T>&, const TrackAlloc<T>&) { return true; }
template <class T>
bool operator!=(const TrackAlloc<T>&, const TrackAlloc<T>&) { return false; }

struct Counted {
    int v;
    Counted() : v(0) { ++ctors; }
    Counted(int x) : v(x) { ++ctors; }
    Counted(const Counted& o) : v(o.v) { ++ctors; }
    Counted(Counted&& o) : v(o.v) { ++ctors; }
    Counted& operator=(const Counted& o) { v = o.v; return *this; }
    Counted& operator=(Counted&& o) { v = o.v; return *this; }
    ~Counted() { ++dtors; }
};

int main() {
    {
        std::vector<int, TrackAlloc<int> > v;
        bool empty_zero = v.empty() && v.size() == 0 && v.capacity() == 0;
        int a0 = allocs;
        v.reserve(4);
        bool grew = v.capacity() >= 4 && v.size() == 0 && allocs == a0 + 1;
        int* p = v.data();
        v.reserve(2);
        bool no_realloc = v.data() == p && allocs == a0 + 1;
        v.push_back(1);
        bool retained = v.data() == p && v[0] == 1;
        std::printf("cap=%d%d%d%d\n", empty_zero, grew, no_realloc, retained);
    }
    {
        allocs = deallocs = 0;
        std::vector<int, TrackAlloc<int> > v;
        int a0 = allocs;
        for (int i = 0; i < 64; ++i) v.push_back(i);
        bool geometric = allocs - a0 <= 12 && v.size() == 64;
        bool ordered = true;
        for (int i = 0; i < 64; ++i) if (v[i] != i) ordered = false;
        std::printf("append=%d%d\n", geometric, ordered);
    }
    {
        std::vector<Counted, TrackAlloc<Counted> > v;
        ctors = dtors = 0;
        v.resize(3);
        bool grown = v.size() == 3 && ctors >= 3;
        int live = ctors - dtors;
        int before = dtors;
        v.resize(1);
        bool shrunk = v.size() == 1 && dtors - before == 2;
        v.resize(4, Counted(9));
        bool filled = v.size() == 4 && v[3].v == 9;
        std::printf("resize=%d%d%d\n", grown, shrunk, filled);
        (void)live;
    }
    {
        std::vector<int, TrackAlloc<int> > v;
        v.reserve(16);
        v.push_back(7);
        int cap_before = (int)v.capacity();
        int a0 = allocs;
        v.shrink_to_fit();
        bool ok = v.size() == 1 && v[0] == 7 && v.capacity() >= 1
                  && v.capacity() <= cap_before && allocs >= a0;
        std::printf("shrink=%d\n", ok);
    }
    {
        std::vector<bool> b;
        b.reserve(32);
        bool cap = b.capacity() >= 32;
        unsigned long long n = (unsigned long long)b.max_size();
        bool ms = n > 0 && n % 8 == 0;
        std::printf("bits=%d%d\n", cap, ms);
    }
    return 0;
}
