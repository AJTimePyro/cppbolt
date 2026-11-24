#include <cstdio>
#include <vector>
#include <utility>

// Explicit destructors are required by cppbolt's template instantiation model.
struct Tracked {
    int id;
    Tracked(int v = 0) : id(v) {}
    Tracked(const Tracked& o) : id(o.id) {}
    Tracked(Tracked&& o) noexcept : id(o.id) { o.id = -1; }
    Tracked& operator=(const Tracked& o) { id = o.id; return *this; }
    Tracked& operator=(Tracked&& o) noexcept { id = o.id; o.id = -1; return *this; }
    ~Tracked() {}
};

struct MoveOnly {
    int id;
    explicit MoveOnly(int v) : id(v) {}
    MoveOnly(const MoveOnly&) = delete;
    MoveOnly& operator=(const MoveOnly&) = delete;
    MoveOnly(MoveOnly&& o) noexcept : id(o.id) { o.id = -1; }
    MoveOnly& operator=(MoveOnly&& o) noexcept { id = o.id; o.id = -1; return *this; }
    ~MoveOnly() {}
};

int main() {
    std::vector<int> a;
    std::vector<int> b(3);
    std::vector<int> c((size_t)4, 7);
    int raw[4] = {1, 2, 3, 4};
    std::vector<int> d(raw, raw + 4);
    std::vector<int> e = {5, 6, 7};
    std::vector<int> f(c);
    std::vector<int> g(std::move(e));
    std::vector<int> h(d, std::allocator<int>());
    printf("sizes: %d %d %d %d %d %d %d %d\n", (int)a.size(), (int)b.size(), (int)c.size(),
           (int)d.size(), (int)e.size(), (int)f.size(), (int)g.size(), (int)h.size());
    printf("b: %d %d %d / c: %d %d %d %d\n", b[0], b[1], b[2], c[0], c[1], c[2], c[3]);

    f = a;
    g = std::move(d);
    printf("assigned: %d %d\n", (int)f.size(), (int)g.size());

    std::vector<int> v;
    v.reserve(8);
    printf("cap=%d empty=%d max=%d\n", (int)v.capacity(), (int)v.empty(), (int)(v.max_size() > 0));
    for (int i = 0; i < 5; ++i) v.push_back(i);
    printf("size=%d front=%d back=%d at=%d data=%d\n", (int)v.size(), v.front(), v.back(), v.at(3), v.data()[2]);
    v.shrink_to_fit();
    printf("shrunk cap=%d\n", (int)v.capacity());
    printf("fwd=");
    for (std::vector<int>::iterator it = v.begin(); it != v.end(); ++it) printf("%d", *it);
    printf(" rev=");
    for (std::vector<int>::reverse_iterator it = v.rbegin(); it != v.rend(); ++it) printf("%d", *it);
    printf(" crbegin=%d cend-ok=%d\n", *v.crbegin(), (int)(v.cbegin() != v.cend()));

    v.insert(v.begin() + 2, 99);
    v.insert(v.end(), (size_t)2, 88);
    v.insert(v.begin() + 1, v.begin() + 3, v.begin() + 5);
    v.emplace(v.begin(), 7);
    printf("inserted size=%d first=%d\n", (int)v.size(), v[0]);
    v.erase(v.begin());
    v.erase(v.begin() + 1, v.begin() + 3);
    printf("erased size=%d\n", (int)v.size());
    v.resize((size_t)3);
    printf("resized=%d\n", (int)v.size());
    v.resize((size_t)5, 42);
    printf("resizedval=%d last=%d\n", (int)v.size(), v[4]);
    v.assign((size_t)2, 11);
    printf("assignval=%d %d %d\n", (int)v.size(), v[0], v[1]);
    v.assign(raw, raw + 3);
    printf("assignrange=%d %d %d %d\n", (int)v.size(), v[0], v[1], v[2]);
    v.pop_back();
    printf("pop=%d\n", (int)v.size());
    v.clear();
    printf("clear=%d %d\n", (int)v.size(), (int)v.empty());

    std::vector<int> w = {1, 2, 3};
    std::vector<int> z = {1, 2, 4};
    printf("cmp=%d %d %d %d %d %d\n", (int)(w == z), (int)(w != z), (int)(w < z),
           (int)(w > z), (int)(w <= z), (int)(w >= z));
    std::swap(w, z);
    printf("swap=%d %d\n", w[2], z[2]);
    w.swap(z);
    printf("member swap=%d %d\n", w[2], z[2]);

    std::vector<MoveOnly> mo;
    mo.push_back(MoveOnly(1));
    mo.emplace_back(2);
    mo.insert(mo.begin(), MoveOnly(3));
    printf("moveonly=%d %d %d %d\n", (int)mo.size(), mo[0].id, mo[1].id, mo[2].id);
    std::vector<Tracked> tr;
    tr.emplace_back(1);
    tr.push_back(Tracked(2));
    printf("tracked=%d id=%d\n", (int)tr.size(), tr[1].id);
    return 0;
}
