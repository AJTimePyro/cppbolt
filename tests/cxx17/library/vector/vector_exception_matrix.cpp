#include <cstdio>
#include <new>
#include <type_traits>
#include <utility>
#include <vector>

static int constructions = 0;
static int destructions = 0;
static int allocations = 0;
static int deallocations = 0;
static int throw_at = -1;
static int throw_construct = 0;
static int throw_allocate = 0;

struct Tracked {
    int v;
    explicit Tracked(int x) : v(x) {
        if (constructions == throw_at) throw 1;
        ++constructions;
    }
    Tracked(const Tracked& o) : v(o.v) {
        if (constructions == throw_at) throw 1;
        ++constructions;
    }
    Tracked(Tracked&& o) : v(o.v) {
        if (constructions == throw_at) throw 1;
        ++constructions;
    }
    Tracked& operator=(const Tracked& o) { v = o.v; return *this; }
    Tracked& operator=(Tracked&& o) { v = o.v; return *this; }
    ~Tracked() { ++destructions; }
};

struct TrackAlloc {
    typedef Tracked value_type;
    template <class U> struct rebind { typedef TrackAlloc other; };
    TrackAlloc(int = 0) {}
    Tracked* allocate(size_t n) {
        if (throw_allocate) throw std::bad_alloc();
        ++allocations;
        return static_cast<Tracked*>(::operator new(n * sizeof(Tracked)));
    }
    void deallocate(Tracked* p, size_t) {
        ++deallocations;
        ::operator delete(p);
    }
    size_t max_size() const { return 256; }
    template <class U, class... Args> void construct(U* p, Args&&... args) {
        if (throw_construct) throw 2;
        ::new ((void*)p) U(static_cast<Args&&>(args)...);
    }
    template <class U> void destroy(U* p) { p->~U(); }
    bool operator==(const TrackAlloc&) const { return true; }
    bool operator!=(const TrackAlloc&) const { return false; }
};

void reset() {
    constructions = 0;
    destructions = 0;
    allocations = 0;
    deallocations = 0;
    throw_at = -1;
    throw_construct = 0;
    throw_allocate = 0;
}

int main() {
    {
        reset();
        std::vector<Tracked, TrackAlloc> v(TrackAlloc(1));
        v.push_back(Tracked(1));
        v.push_back(Tracked(2));
        throw_at = 2;
        int caught = 0;
        try { v.push_back(Tracked(3)); } catch (int) { caught = 1; }
        std::printf("push=%d %d %d\n", caught, (int)v.size(),
                    constructions == destructions + (int)v.size() ? 1 : 0);
    }
    {
        reset();
        std::vector<Tracked, TrackAlloc> v(TrackAlloc(1));
        v.push_back(Tracked(1));
        v.push_back(Tracked(2));
        Tracked x(9);
        throw_at = 4;
        int caught = 0;
        try { v.insert(v.begin(), x); } catch (int) { caught = 1; }
        std::printf("insert=%d %d %d\n", caught, (int)v.size(),
                    constructions == destructions + (int)v.size() + 1 ? 1 : 0);
    }
    {
        reset();
        std::vector<Tracked, TrackAlloc> v(TrackAlloc(1));
        v.push_back(Tracked(1));
        Tracked x(9);
        throw_at = 3;
        int caught = 0;
        try { v.assign(10, x); } catch (int) { caught = 1; }
        std::printf("assign=%d %d %d\n", caught, (int)v.size(),
                    constructions == destructions + (int)v.size() + 1 ? 1 : 0);
    }
    {
        reset();
        std::vector<Tracked, TrackAlloc> v(TrackAlloc(1));
        v.push_back(Tracked(1));
        throw_construct = 1;
        int caught = 0;
        try { v.push_back(Tracked(2)); } catch (int) { caught = 1; }
        std::printf("hook=%d %d %d\n", caught, (int)v.size(),
                    constructions == destructions + (int)v.size() ? 1 : 0);
    }
    {
        reset();
        std::vector<Tracked, TrackAlloc> v(TrackAlloc(1));
        v.push_back(Tracked(1));
        throw_allocate = 1;
        int caught = 0;
        try { v.reserve(20); } catch (const std::bad_alloc&) { caught = 1; }
        std::printf("alloc=%d %d %d\n", caught, (int)v.size(),
                    allocations - deallocations == 1 ? 1 : 0);
    }
    std::printf("storage=%d\n", allocations == deallocations ? 1 : 0);
}
