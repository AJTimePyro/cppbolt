#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

static int constructions = 0;
static int destructions = 0;
static int throw_at = -1;

struct Fragile {
    int v;
    explicit Fragile(int x) : v(x) {
        if (constructions == throw_at)
            throw 1;
        ++constructions;
    }
    Fragile(const Fragile& o) : v(o.v) {
        if (constructions == throw_at)
            throw 1;
        ++constructions;
    }
    Fragile(Fragile&& o) : v(o.v) {
        if (constructions == throw_at)
            throw 1;
        ++constructions;
    }
    ~Fragile() { ++destructions; }
};

struct Tracking {
    typedef Fragile value_type;
    int id;
    explicit Tracking(int i = 0) : id(i) {}
    template <class U> struct rebind { typedef Tracking other; };
    Fragile* allocate(size_t n) { return static_cast<Fragile*>(::operator new(n * sizeof(Fragile))); }
    void deallocate(Fragile* p, size_t) { ::operator delete(p); }
    size_t max_size() const { return 1024; }
    template <class U, class... Args> void construct(U* p, Args&&... args) {
        ::new ((void*)p) U(static_cast<Args&&>(args)...);
    }
    template <class U> void destroy(U* p) { p->~U(); }
    bool operator==(const Tracking& o) const { return id == o.id; }
    bool operator!=(const Tracking& o) const { return id != o.id; }
};

int main() {
    {
        std::vector<Fragile, Tracking> v(Tracking(1));
        v.reserve(2);
        v.push_back(Fragile(1));
        v.push_back(Fragile(2));
        throw_at = constructions;
        int caught = 0;
        try {
            v.push_back(Fragile(3));
        } catch (int) {
            caught = 1;
        }
        std::printf("caught=%d size=%d balanced=%d\n", caught, (int)v.size(),
                    constructions - destructions == (int)v.size() ? 1 : 0);
    }
    std::printf("all=%d\n", constructions == destructions ? 1 : 0);
}
