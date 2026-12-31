#include <cstdio>
#include <functional>
#include <memory>
#include <string>
#include <string_view>
#include <unordered_set>

struct MoveOnlyKey {
    int v;
    explicit MoveOnlyKey(int x) : v(x) {}
    MoveOnlyKey(const MoveOnlyKey&) = delete;
    MoveOnlyKey& operator=(const MoveOnlyKey&) = delete;
    MoveOnlyKey(MoveOnlyKey&& o) noexcept : v(o.v) { o.v = -1; }
    MoveOnlyKey& operator=(MoveOnlyKey&& o) noexcept {
        v = o.v;
        o.v = -1;
        return *this;
    }
    bool operator==(const MoveOnlyKey& o) const { return v == o.v; }
};

struct MoveOnlyHash {
    std::size_t operator()(const MoveOnlyKey& k) const { return static_cast<std::size_t>(k.v); }
};

int main() {
    std::unordered_set<std::string> ss = {"alpha", "beta", "alpha"};
    std::unordered_set<std::string_view> svs;
    std::string_view sv1("one");
    std::string_view sv2("two");
    svs.insert(sv1);
    svs.insert(sv2);
    svs.insert("one");

    std::unordered_set<std::unique_ptr<int> > ups;
    std::unique_ptr<int> up1(new int(42));
    int* raw1 = up1.get();
    ups.insert(static_cast<std::unique_ptr<int>&&>(up1));
    ups.emplace(new int(99));
    std::unique_ptr<int> probe(new int(42));
    int up_found = 0;
    for (std::unordered_set<std::unique_ptr<int> >::const_iterator it = ups.begin(); it != ups.end(); ++it) {
        if (it->get() == raw1 && **it == 42) up_found = (int)(ups.find(*it) == it);
    }
    ups.erase(ups.begin());
    std::printf("keys=%d %d %d %d %d\n",
                (int)(ss.size() == 2 && ss.count("beta") == 1),
                (int)(svs.size() == 2 && svs.count("two") == 1 &&
                      svs.find("two") != svs.end() && svs.find("missing") == svs.end()),
                up_found, (int)(ups.count(probe) == 0), (int)ups.size());

    std::unordered_set<MoveOnlyKey, MoveOnlyHash> mos;
    mos.emplace(11);
    mos.insert(MoveOnlyKey(22));
    std::unordered_set<MoveOnlyKey, MoveOnlyHash> mos2(
        static_cast<std::unordered_set<MoveOnlyKey, MoveOnlyHash>&&>(mos));
    MoveOnlyKey needle(22);
    mos2.erase(MoveOnlyKey(11));
    std::printf("move_only=%d %d %d\n",
                (int)mos.empty(), (int)mos2.size(), (int)(mos2.find(needle) != mos2.end()));
    return 0;
}
