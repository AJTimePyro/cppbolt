#include <cstdio>
#include <map>

typedef std::map<int, int> M;

static int invariants(const M& m) {
#ifdef _MINI_STL_MAP_
    return m.check_invariants() ? 1 : 0;
#else
    (void)m;
    return 1;
#endif
}

static void print(const M& m) {
    for (M::const_iterator it = m.begin(); it != m.end(); ++it) {
        std::printf("%d:%d ", it->first, it->second);
    }
    std::printf("| size=%d inv=%d\n", (int)m.size(), invariants(m));
}

int main() {
    M m;
    for (int i = 1; i <= 7; ++i) m[i] = i * 10;

    M::iterator ret = m.erase(m.begin(), m.find(4));
    std::printf("ret=%d ", ret->first);
    print(m);

    M::iterator same = m.find(5);
    ret = m.erase(same, same);
    std::printf("noop=%d ", ret->first);
    print(m);

    ret = m.erase(m.find(5), m.find(7));
    std::printf("ret=%d ", ret->first);
    print(m);

    M t;
    for (int i = 1; i <= 7; ++i) t[i] = i;
    M::iterator it = t.find(4);
    it = t.erase(it);
    std::printf("two-child-next=%d ", it->first);
    print(t);

    it = t.begin();
    while (it != t.end()) it = t.erase(it);
    std::printf("drained size=%d empty=%d inv=%d\n", (int)t.size(), (int)t.empty(), invariants(t));

    ret = t.erase(t.begin(), t.end());
    std::printf("on-empty=%d\n", ret == t.end());

    t[42] = 1;
    t[7] = 2;
    print(t);
}
