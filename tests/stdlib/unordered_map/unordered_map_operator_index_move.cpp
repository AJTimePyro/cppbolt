#include <cstdio>
#include <unordered_map>

struct K {
    int v;
    K(int x) : v(x) {}
    K(const K& o) : v(o.v) { ++copies; }
    K(K&& o) : v(o.v) { ++moves; }
    K& operator=(const K& o) = default;
    K& operator=(K&& o) = default;
    static int copies;
    static int moves;
};
int K::copies = 0;
int K::moves = 0;

struct KH {
    unsigned long operator()(const K& k) const { return (unsigned long)k.v; }
};

struct KE {
    bool operator()(const K& a, const K& b) const { return a.v == b.v; }
};

int main() {
    std::unordered_map<K, int, KH, KE> m;
    m[K{1}] = 2;
    std::printf("copies=%d moves=%d size=%d\n", K::copies, K::moves, (int)m.size());
    return 0;
}
