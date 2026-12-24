#include <cstdio>
#include <set>

typedef std::set<int> S;

static int invariants(const S& s) {
#ifdef _MINI_STL_SET_
    return s.check_invariants() ? 1 : 0;
#else
    (void)s;
    return 1;
#endif
}

static void print(const S& s) {
    for (S::const_iterator it = s.begin(); it != s.end(); ++it) std::printf("%d ", *it);
    std::printf("| size=%d inv=%d\n", (int)s.size(), invariants(s));
}

int main() {
    S s;
    for (int i = 0; i < 8; ++i) s.insert(i);

    S::iterator ret = s.erase(s.find(3), s.find(6));
    std::printf("ret=%d ", *ret);
    print(s);

    S t;
    for (int i = 1; i <= 7; ++i) t.insert(i);
    S::iterator it = t.find(4);
    it = t.erase(it);
    std::printf("two-child-next=%d ", *it);
    print(t);

    s.clear();
    std::printf("cleared size=%d empty=%d inv=%d\n", (int)s.size(), (int)s.empty(), invariants(s));
    s.insert(9);
    print(s);
}
