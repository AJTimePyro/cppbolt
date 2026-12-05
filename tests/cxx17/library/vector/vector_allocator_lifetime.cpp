#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

static int constructions = 0;
static int destructions = 0;
static int allocations = 0;
static int deallocations = 0;

struct Pair {
    int a, b;
    Pair(int x, int y) : a(x), b(y) {}
    Pair(const Pair& o) : a(o.a), b(o.b) {}
    Pair(Pair&& o) : a(o.a), b(o.b) { o.a = -1; }
    Pair& operator=(const Pair& o) { a = o.a; b = o.b; return *this; }
    Pair& operator=(Pair&& o) { a = o.a; b = o.b; o.a = -1; return *this; }
    ~Pair() {}
};

struct TrackingAlloc {
    typedef Pair value_type;
    typedef int id_type;
    int id;
    explicit TrackingAlloc(int i = 0) : id(i) {}
    template <class U> struct rebind { typedef TrackingAlloc other; };
    Pair* allocate(size_t n) {
        ++allocations;
        return static_cast<Pair*>(::operator new(n * sizeof(Pair)));
    }
    void deallocate(Pair* p, size_t) {
        ++deallocations;
        ::operator delete(p);
    }
    size_t max_size() const { return 1024; }
    template <class U, class... Args> void construct(U* p, Args&&... args) {
        ++constructions;
        ::new ((void*)p) U(static_cast<Args&&>(args)...);
    }
    template <class U> void destroy(U* p) {
        ++destructions;
        p->~U();
    }
    bool operator==(const TrackingAlloc& o) const { return id == o.id; }
    bool operator!=(const TrackingAlloc& o) const { return id != o.id; }
};

int main() {
    {
        TrackingAlloc a(7);
        std::vector<Pair, TrackingAlloc> v(a);
        v.emplace_back(1, 2);
        v.push_back(Pair(3, 4));
        v.insert(v.begin(), Pair(5, 6));
        v.resize(5, Pair(7, 8));
        v.reserve(32);
        v.erase(v.begin());
        v.assign(2, Pair(9, 10));
        v.clear();
        std::printf("live=%d\n", constructions == destructions ? 1 : 0);
    }
    std::printf("storage=%d\n", allocations == deallocations ? 1 : 0);
    return 0;
}
