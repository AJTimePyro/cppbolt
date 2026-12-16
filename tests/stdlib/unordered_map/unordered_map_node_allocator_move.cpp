#include <cstdio>
#include <memory>
#include <unordered_map>

static int g_copies = 0;
static int g_moves = 0;

template <class T>
struct MoveCountAlloc {
    typedef T value_type;
    int id;
    MoveCountAlloc(int i = 0) : id(i) {}
    MoveCountAlloc(const MoveCountAlloc& o) : id(o.id) { ++g_copies; }
    MoveCountAlloc(MoveCountAlloc&& o) : id(o.id) { ++g_moves; }
    template <class U>
    MoveCountAlloc(const MoveCountAlloc<U>& o) : id(o.id) { ++g_copies; }
    T* allocate(std::size_t n) { return std::allocator<T>().allocate(n); }
    void deallocate(T* p, std::size_t n) { std::allocator<T>().deallocate(p, n); }
    friend bool operator==(MoveCountAlloc a, MoveCountAlloc b) { return a.id == b.id; }
    friend bool operator!=(MoveCountAlloc a, MoveCountAlloc b) { return !(a == b); }
};

typedef std::unordered_map<int, int, std::hash<int>, std::equal_to<int>,
                           MoveCountAlloc<std::pair<const int, int> > >
    Map;

int main() {
    Map m(MoveCountAlloc<std::pair<const int, int> >(1));
    m[1] = 10;
    Map::node_type nh = m.extract(1);

    g_copies = 0;
    g_moves = 0;
    Map::node_type nh2 = static_cast<Map::node_type&&>(nh);
    std::printf("move-ctor copies=%d moves=%d source-empty=%d\n", g_copies, g_moves,
                (int)nh.empty());

    g_copies = 0;
    g_moves = 0;
    Map::node_type nh3;
    nh3 = static_cast<Map::node_type&&>(nh2);
    std::printf("move-assign copies=%d moves=%d source-empty=%d\n", g_copies, g_moves,
                (int)nh2.empty());
}
