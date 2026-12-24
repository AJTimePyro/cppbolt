#include <cstdio>
#include <functional>
#include <initializer_list>
#include <memory>
#include <type_traits>
#include <unordered_set>
#include <utility>
#include <vector>

struct ConstantHash {
    std::size_t operator()(int) const { return 1; }
};

struct TaggedKey {
    int key;
    int tag;
    TaggedKey(int k, int t) : key(k), tag(t) {}
    bool operator==(const TaggedKey& o) const { return key == o.key && tag == o.tag; }
};

struct TaggedHash {
    std::size_t operator()(const TaggedKey& k) const { return static_cast<std::size_t>(k.key); }
};

struct TaggedEq {
    bool operator()(const TaggedKey& a, const TaggedKey& b) const { return a.key == b.key; }
};

int main() {
    typedef std::unordered_multiset<int> MSet;
    static_assert(std::is_same<MSet::iterator, MSet::const_iterator>::value, "const iter");
    static_assert(std::is_same<MSet::local_iterator, MSet::const_local_iterator>::value, "const local iter");

    MSet ms0;
    std::printf("empty=%d size=%d std_empty=%d std_size=%d\n",
                (int)ms0.empty(), (int)ms0.size(), (int)std::empty(ms0), (int)std::size(ms0));

    // Constructors and assignment
    std::vector<int> src = {1, 2, 1, 3, 2, 1};
    MSet r1(src.begin(), src.end());
    MSet r2(src.begin(), src.end(), 13, std::allocator<int>());
    MSet il1 = {1, 2, 1, 3, 2, 1};
    MSet il2({4, 4, 5}, 11, std::hash<int>(), std::allocator<int>());
    MSet cp(il1);
    MSet cp_a(il1, std::allocator<int>());
    MSet mv(static_cast<MSet&&>(cp));
    MSet mv_a(static_cast<MSet&&>(mv), std::allocator<int>());
    MSet asg;
    asg = il2;
    asg = {1, 1, 2};
    std::printf("ctors=%d %d %d %d %d %d %d\n",
                (int)r1.size(), (int)r2.size(), (int)il1.count(1),
                (int)cp_a.size(), (int)mv_a.size(), (int)mv.empty(), (int)asg.size());

    // Modifiers: insert, emplace, emplace_hint
    MSet m;
    int lv = 7;
    MSet::iterator i1 = m.insert(lv);
    MSet::iterator i2 = m.insert(7);
    MSet::iterator i3 = m.insert(i1, 7);
    int rv = 9;
    MSet::iterator i4 = m.insert(i3, static_cast<int&&>(rv));
    MSet::iterator e1 = m.emplace(7);
    MSet::iterator e2 = m.emplace_hint(e1, 9);
    int arr[] = {7, 11};
    m.insert(arr, arr + 2);
    m.insert({11, 11});
    (void)i2;
    (void)i4;
    (void)e2;
    std::printf("counts=%d %d %d %d %d\n",
                (int)m.size(), (int)m.count(7), (int)m.count(9),
                (int)m.count(11), (int)m.count(99));

    // equal_range (non-const and const)
    const MSet& cm = m;
    std::pair<MSet::iterator, MSet::iterator> er = m.equal_range(7);
    int er_n = 0;
    for (MSet::iterator it = er.first; it != er.second; ++it) {
        if (*it == 7) ++er_n;
    }
    std::pair<MSet::const_iterator, MSet::const_iterator> cer = cm.equal_range(11);
    int cer_n = 0;
    for (MSet::const_iterator it = cer.first; it != cer.second; ++it) {
        if (*it == 11) ++cer_n;
    }
    std::pair<MSet::const_iterator, MSet::const_iterator> miss = cm.equal_range(999);
    std::printf("equal_range=%d %d %d\n",
                er_n, cer_n, (int)(miss.first == cm.end() && miss.second == cm.end()));

    // erase(key), erase(const_iterator), erase(first, last)
    MSet::size_type removed7 = m.erase(7);
    MSet::size_type removed99 = m.erase(99);
    MSet::iterator it9 = m.find(9);
    m.erase(it9);
    std::printf("erase=%d %d %d %d\n",
                (int)removed7, (int)removed99, (int)m.count(9), (int)m.size());
    m.erase(m.begin(), m.end());
    std::printf("after_range_erase=%d\n", (int)m.size());

    // operator== / operator!= with permuted equivalent duplicates
    typedef std::unordered_multiset<TaggedKey, TaggedHash, TaggedEq> TagSet;
    TagSet t1;
    t1.emplace(1, 10);
    t1.emplace(1, 20);
    t1.emplace(1, 30);
    t1.emplace(2, 1);
    TagSet t2;
    t2.emplace(1, 30);
    t2.emplace(2, 1);
    t2.emplace(1, 10);
    t2.emplace(1, 20);
    TagSet t3;
    t3.emplace(1, 10);
    t3.emplace(1, 20);
    t3.emplace(1, 99);
    t3.emplace(2, 1);
    TagSet t4;
    t4.emplace(1, 10);
    t4.emplace(1, 20);
    t4.emplace(2, 1);
    std::printf("perm_eq=%d %d %d %d\n",
                (int)(t1 == t2), (int)(t1 != t2),
                (int)(t1 == t3), (int)(t1 == t4));

    // rehash / reserve / swap / clear with collisions
    typedef std::unordered_multiset<int, ConstantHash> CollSet;
    CollSet c1 = {1, 2, 1, 2, 3};
    c1.max_load_factor(0.5f);
    c1.reserve(20);
    c1.rehash(64);
    CollSet c2 = {9, 9};
    c1.swap(c2);
    int sw1 = (int)(c1.size() == 2 && c2.size() == 5 && c2.count(1) == 2 && c2.count(2) == 2);
    using std::swap;
    swap(c1, c2);
    int sw2 = (int)(c1.size() == 5 && c1.bucket_count() >= 64 && c2.size() == 2);
    c1.clear();
    std::printf("coll_swap=%d %d %d\n", sw1, sw2, (int)c1.empty());
    return 0;
}
