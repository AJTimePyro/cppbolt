#include <cstdio>
#include <functional>
#include <initializer_list>
#include <memory>
#include <type_traits>
#include <unordered_set>
#include <utility>
#include <vector>

static int g_track_alloc_count = 0;

template <class T>
struct TrackAlloc {
    typedef T value_type;
    int id;
    explicit TrackAlloc(int i = 0) : id(i) {}
    template <class U>
    TrackAlloc(const TrackAlloc<U>& o) : id(o.id) {}
    T* allocate(std::size_t n) {
        ++g_track_alloc_count;
        return static_cast<T*>(::operator new(n * sizeof(T)));
    }
    void deallocate(T* p, std::size_t) {
        --g_track_alloc_count;
        ::operator delete(p);
    }
    template <class U>
    bool operator==(const TrackAlloc<U>& o) const { return id == o.id; }
    template <class U>
    bool operator!=(const TrackAlloc<U>& o) const { return id != o.id; }
};

struct NonDefaultHash {
    int seed;
    int mod;
    NonDefaultHash(int s, int m) : seed(s), mod(m) {}
    std::size_t operator()(int x) const {
        int r = ((x % mod) + mod) % mod;
        return static_cast<std::size_t>(r * 2654435761u + static_cast<unsigned>(seed));
    }
};

struct NonDefaultEq {
    int mod;
    explicit NonDefaultEq(int m) : mod(m) {}
    bool operator()(int a, int b) const {
        return (((a % mod) + mod) % mod) == (((b % mod) + mod) % mod);
    }
};

struct ModHash {
    int mod;
    explicit ModHash(int m) : mod(m) {}
    std::size_t operator()(int x) const { return static_cast<std::size_t>(x % mod); }
};

static int sorted_check(const std::unordered_set<int>& s, const int* expected, int count) {
    int buf[64];
    int n = 0;
    for (std::unordered_set<int>::const_iterator it = s.cbegin(); it != s.cend(); ++it) {
        if (n < 64) buf[n++] = *it;
    }
    if (n != count) return 0;
    for (int i = 1; i < n; ++i) {
        int k = buf[i];
        int j = i - 1;
        while (j >= 0 && buf[j] > k) {
            buf[j + 1] = buf[j];
            --j;
        }
        buf[j + 1] = k;
    }
    for (int i = 0; i < count; ++i) {
        if (buf[i] != expected[i]) return 0;
    }
    return 1;
}

int main() {
    typedef std::unordered_set<int> IntSet;
    static_assert(std::is_same<IntSet::key_type, int>::value, "key_type");
    static_assert(std::is_same<IntSet::value_type, int>::value, "value_type");
    static_assert(std::is_same<IntSet::iterator, IntSet::const_iterator>::value, "const iter");
    static_assert(std::is_same<IntSet::local_iterator, IntSet::const_local_iterator>::value, "const local iter");

    IntSet s0;
    std::printf("default empty=%d size=%d std_empty=%d std_size=%d max_pos=%d\n",
                (int)s0.empty(), (int)s0.size(), (int)std::empty(s0), (int)std::size(s0),
                (int)(s0.max_size() > 0));

    // Bucket/hash/eq/alloc constructors including non-default-constructible Hash/Pred
    {
        typedef std::unordered_set<int, NonDefaultHash, NonDefaultEq, TrackAlloc<int> > CustomSet;
        NonDefaultHash ndh(7, 10);
        NonDefaultEq nde(10);
        TrackAlloc<int> a1(1);
        TrackAlloc<int> a2(2);

        CustomSet c_n(11, ndh, nde, a1);
        c_n.insert(12);
        c_n.insert(22); // equal mod 10 to 12
        c_n.insert(15);
        std::printf("custom n=%d size=%d hf=%d eq=%d alloc=%d\n",
                    (int)(c_n.bucket_count() >= 11), (int)c_n.size(),
                    (int)(c_n.hash_function().seed == 7), (int)(c_n.key_eq().mod == 10),
                    (int)(c_n.get_allocator().id == 1));

        CustomSet c_alloc(11, ndh, nde, a1);
        c_alloc.insert(3);
        IntSet s_n(8);
        IntSet s_na(8, std::allocator<int>());
        IntSet s_nha(8, std::hash<int>(), std::allocator<int>());
        IntSet s_nhe(8, std::hash<int>(), std::equal_to<int>());
        std::printf("ctors_n=%d %d %d %d %d\n",
                    (int)(c_alloc.size() == 1), (int)(s_n.bucket_count() >= 8),
                    (int)(s_na.bucket_count() >= 8), (int)(s_nha.bucket_count() >= 8),
                    (int)(s_nhe.bucket_count() >= 8));

        std::vector<int> src = {5, 3, 5, 1, 9};
        IntSet r1(src.begin(), src.end());
        IntSet r2(src.begin(), src.end(), 13);
        IntSet r3(src.begin(), src.end(), 13, std::allocator<int>());
        IntSet r4(src.begin(), src.end(), 13, std::hash<int>(), std::allocator<int>());
        CustomSet r5(src.begin(), src.end(), 13, ndh, nde, a1);
        const int exp_r[] = {1, 3, 5, 9};
        std::printf("range=%d %d %d %d %d\n",
                    sorted_check(r1, exp_r, 4), sorted_check(r2, exp_r, 4),
                    sorted_check(r3, exp_r, 4), sorted_check(r4, exp_r, 4),
                    (int)(r5.size() == 4));

        IntSet il1 = {4, 2, 4, 8};
        IntSet il2({4, 2, 8}, 11);
        IntSet il3({4, 2, 8}, 11, std::allocator<int>());
        IntSet il4({4, 2, 8}, 11, std::hash<int>(), std::allocator<int>());
        CustomSet il5({1, 11, 2, 12}, 11, ndh, nde, a1);
        const int exp_il[] = {2, 4, 8};
        std::printf("il=%d %d %d %d %d\n",
                    sorted_check(il1, exp_il, 3), sorted_check(il2, exp_il, 3),
                    sorted_check(il3, exp_il, 3), sorted_check(il4, exp_il, 3),
                    (int)(il5.size() == 2));

        // Copy, move, alloc-extended copy, alloc-extended move (same and different alloc)
        typedef std::unordered_set<int, std::hash<int>, std::equal_to<int>, TrackAlloc<int> > TSet;
        TSet base({10, 20, 30}, 17, std::hash<int>(), std::equal_to<int>(), a1);
        TSet t_alloc(a1);
        TSet cp(base);
        TSet cp_diff(base, a2);
        TSet mv(static_cast<TSet&&>(cp));
        TSet mv_same(static_cast<TSet&&>(mv), a1);
        TSet mv_diff(static_cast<TSet&&>(mv_same), a2);
        std::printf("alloc_ext=%d %d %d %d %d\n",
                    (int)(t_alloc.empty() && t_alloc.get_allocator().id == 1),
                    (int)(cp_diff.size() == 3 && cp_diff.get_allocator().id == 2 && cp_diff.bucket_count() >= 17),
                    (int)(mv_diff.size() == 3 && mv_diff.get_allocator().id == 2 && mv_diff.count(20) == 1),
                    (int)(mv.empty() && mv_same.empty()),
                    (int)(base.size() == 3));
    }
    std::printf("track_balanced=%d\n", (int)(g_track_alloc_count == 0));

    // Assignments
    IntSet il1 = {4, 2, 4, 8};
    IntSet asg;
    asg = il1;
    IntSet asg_mv;
    asg_mv = static_cast<IntSet&&>(asg);
    asg_mv = {7, 3, 7, 11};
    const int exp_asg[] = {3, 7, 11};
    asg_mv = asg_mv;
    std::printf("assign=%d %d\n",
                sorted_check(asg_mv, exp_asg, 3), (int)asg.empty());

    // Modifiers: insert (lvalue, rvalue, hint, range, il), emplace, emplace_hint
    IntSet m;
    int lv = 10;
    std::pair<IntSet::iterator, bool> ins1 = m.insert(lv);
    std::pair<IntSet::iterator, bool> ins2 = m.insert(lv);
    std::pair<IntSet::iterator, bool> ins3 = m.insert(20);
    IntSet::iterator h1 = m.insert(m.cbegin(), 30);
    int rv = 40;
    IntSet::iterator h2 = m.insert(h1, static_cast<int&&>(rv));
    std::pair<IntSet::iterator, bool> em1 = m.emplace(50);
    IntSet::iterator em2 = m.emplace_hint(em1.first, 60);
    int arr[] = {70, 80, 20};
    m.insert(arr, arr + 3);
    m.insert({90, 100});
    std::printf("mods=%d %d %d %d %d %d %d\n",
                (int)ins1.second, (int)ins2.second, (int)ins3.second,
                (int)(*h1 == 30), (int)(*h2 == 40), (int)(em1.second && *em2 == 60),
                (int)m.size());
    std::printf("std_range_m=%d %d\n", (int)std::empty(m), (int)std::size(m));

    // Lookup: find, count, equal_range (non-const and const)
    const IntSet& cm = m;
    std::pair<IntSet::iterator, IntSet::iterator> er = m.equal_range(30);
    std::pair<IntSet::iterator, IntSet::iterator> er_miss = m.equal_range(999);
    std::pair<IntSet::const_iterator, IntSet::const_iterator> cer = cm.equal_range(30);
    std::pair<IntSet::const_iterator, IntSet::const_iterator> cer_miss = cm.equal_range(999);
    IntSet::iterator er_next = er.first;
    ++er_next;
    IntSet::const_iterator cer_next = cer.first;
    ++cer_next;
    std::printf("lookup=%d %d %d %d %d %d %d\n",
                (int)(m.find(50) != m.end() && *m.find(50) == 50),
                (int)(cm.find(999) == cm.end()),
                (int)(cm.count(20) == 1 && cm.count(999) == 0),
                (int)(er.first != m.end() && *er.first == 30 && er_next == er.second),
                (int)(er_miss.first == m.end() && er_miss.second == m.end()),
                (int)(cer.first != cm.end() && *cer.first == 30 && cer_next == cer.second),
                (int)(cer_miss.first == cm.end() && cer_miss.second == cm.end()));

    // Bucket interface & hash policy
    m.rehash(128);
    m.max_load_factor(0.5f);
    m.reserve(80);
    IntSet::size_type bc = m.bucket_count();
    std::size_t local_total = 0;
    std::size_t local_const_total = 0;
    for (IntSet::size_type b = 0; b < bc; ++b) {
        std::size_t bs = 0;
        for (IntSet::local_iterator lit = m.begin(b); lit != m.end(b); ++lit) ++bs;
        if (bs != m.bucket_size(b)) local_total = 9999;
        local_total += bs;
        for (IntSet::const_local_iterator clit = cm.cbegin(b); clit != cm.cend(b); ++clit) {
            ++local_const_total;
        }
    }
    IntSet::size_type b30 = m.bucket(30);
    std::printf("buckets=%d %d %d %d %d %d\n",
                (int)(bc >= 160), (int)(m.max_bucket_count() >= bc),
                (int)(local_total == m.size() && local_const_total == m.size()),
                (int)(b30 < bc),
                (int)(m.load_factor() <= m.max_load_factor()),
                (int)(m.max_load_factor() == 0.5f));

    // Erase: const_iterator, key, loop, range, clear
    IntSet::size_type before_erase = m.size();
    IntSet::size_type e_hit = m.erase(30);
    IntSet::size_type e_miss = m.erase(30);
    int e_key_ok = (int)(m.size() + 1 == before_erase && cm.count(30) == 0 && cm.count(20) == 1);
    IntSet::iterator e_it = m.erase(m.find(50));
    int e_it_ok = (int)(e_it == m.end() || *e_it != 50);
    int erased_evens = 0;
    for (IntSet::iterator it = m.begin(); it != m.end();) {
        if (*it % 20 == 0) {
            it = m.erase(it);
            ++erased_evens;
        } else {
            ++it;
        }
    }
    m.erase(m.begin(), m.end());
    int size_after_range_erase = (int)m.size();
    m.insert(1);
    m.clear();
    std::printf("erase=%d %d %d %d %d %d %d\n",
                (int)e_hit, (int)e_miss, e_key_ok, e_it_ok,
                erased_evens, size_after_range_erase, (int)m.size());

    // swap (member and ADL)
    IntSet swa = {1, 2};
    IntSet swb = {3, 4, 5};
    swa.swap(swb);
    int sw1 = (int)(swa.size() == 3 && swb.size() == 2 && swa.count(4) == 1 && swb.count(1) == 1);
    using std::swap;
    swap(swa, swb);
    int sw2 = (int)(swa.size() == 2 && swb.size() == 3 && swa.count(2) == 1 && swb.count(5) == 1);
    std::printf("swap=%d %d\n", sw1, sw2);

    // operator== / operator!= across different bucket counts and stateful hashers
    typedef std::unordered_set<int, ModHash> ModSet;
    ModSet eq_a({1, 2, 3, 14}, 5, ModHash(5));
    ModSet eq_b({14, 3, 1, 2}, 41, ModHash(7));
    ModSet eq_c({1, 2, 3, 15}, 5, ModHash(5));
    std::printf("eq=%d %d %d %d\n",
                (int)(eq_a == eq_b), (int)(eq_a != eq_b),
                (int)(eq_a == eq_c), (int)(eq_a != eq_c));

    m.insert(42);
    const IntSet::node_type extracted = m.extract(42);
    std::printf("node_allocator=%d\n", (int)(extracted.get_allocator() == std::allocator<int>()));
    return 0;
}
