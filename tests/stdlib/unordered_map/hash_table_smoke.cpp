// Smoke test for the adapted upstream __hash_table behind unordered_map.
#include <cstdio>
#include <detail/containers/hash_table.h>

int main() {
    using Table =
        std::__hash_table<int, int, std::hash<int>, std::equal_to<int>, std::allocator<std::pair<const int, int> > >;
    Table t;
    t.emplace(1, 10);
    t.emplace(2, 20);
    t.insert(std::pair<const int, int>(3, 30));
    t[4] = 40;
    std::printf("size=%d\n", (int)t.size());
    std::printf("find=%d %d\n", t.find(2) != t.end(), t.find(9) != t.end());
    std::printf("at=%d count=%d\n", t.at(3), (int)t.count(4));
    std::printf("range=%d\n", t.equal_range(3).first != t.equal_range(3).second);

    int local_keys = 0;
    for (std::size_t n = 0; n < t.bucket_count(); ++n)
        for (auto it = t.begin(n); it != t.end(n); ++it)
            local_keys += it->first;
    std::printf("local_keys=%d\n", local_keys);

    t.max_load_factor(0.5f);
    std::printf("mlf=%d\n", t.max_load_factor() == 0.5f);
    t.rehash(1);
    t.reserve(64);
    std::printf("rehashed=%d\n", t.bucket_count() > 0);

    Table copy(t);
    Table moved(static_cast<Table&&>(copy));
    std::printf("copied=%d moved=%d source=%d\n", (int)t.size(), (int)moved.size(), (int)copy.size());
    Table assigned;
    assigned = t;
    std::printf("assigned=%d\n", (int)assigned.size());

    t.erase(2);
    t.erase(t.begin());
    std::printf("after_erase=%d\n", (int)t.size());
    t.clear();
    std::printf("cleared=%d empty=%d\n", (int)t.size(), (int)t.empty());
    return 0;
}
