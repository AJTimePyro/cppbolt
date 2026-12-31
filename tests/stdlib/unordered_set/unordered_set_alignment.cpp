#include <cstddef>
#include <cstdio>
#include <unordered_set>

struct alignas(32) BigAlign {
    int x;
    int y;
    BigAlign(int a, int b) : x(a), y(b) {}
    bool operator==(const BigAlign& o) const { return x == o.x && y == o.y; }
};

struct BigAlignHash {
    std::size_t operator()(const BigAlign& v) const {
        return static_cast<std::size_t>(v.x * 131 + v.y);
    }
};

template <class Set>
static int all_aligned(const Set& s, std::size_t align) {
    for (typename Set::const_iterator it = s.begin(); it != s.end(); ++it) {
        if (reinterpret_cast<std::size_t>(&*it) % align != 0) return 0;
    }
    return 1;
}

int main() {
    std::unordered_set<BigAlign, BigAlignHash> big_s;
    for (int i = 0; i < 8; ++i) big_s.emplace(i, i * 2);

    std::unordered_multiset<BigAlign, BigAlignHash> big_ms;
    for (int i = 0; i < 4; ++i) {
        big_ms.emplace(i, 1);
        big_ms.emplace(i, 1);
    }

    std::unordered_set<double> ds = {1.5, 2.5, 3.5, 4.5};
    std::unordered_set<long long> ls = {10LL, 20LL, 30LL, 40LL};
    std::unordered_multiset<double> dms = {1.5, 1.5, 2.5};
    std::unordered_multiset<long long> lms = {10LL, 10LL, 20LL};

    std::printf("big=%d %d\n",
                all_aligned(big_s, 32), all_aligned(big_ms, 32));
    std::printf("alignof=%d %d\n",
                (int)alignof(double), (int)alignof(long long));
    std::printf("scalars=%d %d %d %d\n",
                all_aligned(ds, alignof(double)), all_aligned(ls, alignof(long long)),
                all_aligned(dms, alignof(double)), all_aligned(lms, alignof(long long)));
    return 0;
}
