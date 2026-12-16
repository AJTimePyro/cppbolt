#include <cstdio>
#include <memory>
#include <unordered_map>
#include <utility>

static int g_allocs = 0;
static int g_deallocs = 0;

template <class T>
struct CountAlloc {
    typedef T value_type;
    int id;
    CountAlloc(int i = 0) : id(i) {}
    template <class U>
    CountAlloc(const CountAlloc<U>& o) : id(o.id) {}
    T* allocate(std::size_t n) {
        ++g_allocs;
        return std::allocator<T>().allocate(n);
    }
    void deallocate(T* p, std::size_t n) {
        ++g_deallocs;
        std::allocator<T>().deallocate(p, n);
    }
    friend bool operator==(CountAlloc a, CountAlloc b) { return a.id == b.id; }
    friend bool operator!=(CountAlloc a, CountAlloc b) { return !(a == b); }
};

struct Tracked {
    static int dtors;
    int v;
    Tracked(int x) : v(x) {}
    Tracked(const Tracked& o) : v(o.v) {}
    ~Tracked() { ++dtors; }
};
int Tracked::dtors = 0;

typedef std::unordered_map<int, Tracked, std::hash<int>, std::equal_to<int>,
                           CountAlloc<std::pair<const int, Tracked> > >
    Map;
typedef std::unordered_multimap<int, Tracked, std::hash<int>, std::equal_to<int>,
                                CountAlloc<std::pair<const int, Tracked> > >
    MultiMap;

int main() {
    {
        Map m(0, std::hash<int>(), std::equal_to<int>(),
              CountAlloc<std::pair<const int, Tracked> >(1));
        m.insert(std::make_pair(1, Tracked(10)));
        m.insert(std::make_pair(2, Tracked(20)));

        Map::node_type nh = m.extract(1);
        std::printf("extracted empty=%d value=%d\n", (int)nh.empty(), nh.mapped().v);
        std::printf("alloc equal=%d\n", nh.get_allocator() == m.get_allocator());

        Tracked::dtors = 0;
        Map::node_type empty;
        nh = std::move(empty);
        std::printf("after move assign empty=%d dtors=%d\n", (int)nh.empty(), Tracked::dtors);

        Map::node_type nh2 = m.extract(2);
        Tracked::dtors = 0;
        nh = std::move(nh2);
        std::printf("move assign value=%d source empty=%d dtors=%d\n", nh.mapped().v,
                    (int)nh2.empty(), Tracked::dtors);

        MultiMap mm(0, std::hash<int>(), std::equal_to<int>(),
                    CountAlloc<std::pair<const int, Tracked> >(1));
        mm.insert(std::move(nh));
        std::printf("cross insert size=%d\n", (int)mm.size());
    }
    std::printf("dtors after scope=%d\n", Tracked::dtors);
    std::printf("nodes balanced=%d\n", (int)(g_allocs == g_deallocs));

    Map m;
    MultiMap mm;
    m.insert(std::make_pair(1, Tracked(1)));
    m.insert(std::make_pair(2, Tracked(2)));
    mm.insert(std::make_pair(2, Tracked(22)));
    mm.insert(std::make_pair(3, Tracked(3)));
    mm.merge(m);
    std::printf("after multimap merge map=%d multimap=%d\n", (int)m.size(),
                (int)mm.size());
    m.merge(mm);
    // Which duplicate of key 2 survives depends on the unspecified iteration
    // order, so only assert order-independent properties.
    int sum = 0;
    for (Map::iterator it = m.begin(); it != m.end(); ++it) sum += it->second.v;
    for (MultiMap::iterator it = mm.begin(); it != mm.end(); ++it) sum += it->second.v;
    std::printf("after map merge map=%d multimap=%d count2=%d sum=%d\n", (int)m.size(),
                (int)mm.size(), (int)m.count(2), sum);
}
