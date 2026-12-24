#include <cstdio>
#include <functional>
#include <memory>
#include <string>
#include <type_traits>
#include <unordered_set>
#include <utility>

static int g_alloc_balance = 0;

template <class T>
struct CountingAlloc {
    typedef T value_type;
    CountingAlloc() {}
    template <class U>
    CountingAlloc(const CountingAlloc<U>&) {}
    T* allocate(std::size_t n) {
        ++g_alloc_balance;
        return static_cast<T*>(::operator new(n * sizeof(T)));
    }
    void deallocate(T* p, std::size_t) {
        --g_alloc_balance;
        ::operator delete(p);
    }
    template <class U>
    bool operator==(const CountingAlloc<U>&) const { return true; }
    template <class U>
    bool operator!=(const CountingAlloc<U>&) const { return false; }
};

struct AltHash {
    std::size_t operator()(int x) const { return static_cast<std::size_t>(x * 31 + 7); }
};

struct AltEq {
    bool operator()(int a, int b) const { return a == b; }
};

int main() {
    {
        typedef std::unordered_set<int, std::hash<int>, std::equal_to<int>, CountingAlloc<int> > Set;
        typedef std::unordered_set<int, AltHash, AltEq, CountingAlloc<int> > AltSet;
        typedef std::unordered_multiset<int, AltHash, AltEq, CountingAlloc<int> > AltMSet;
        typedef Set::node_type SetNode;
        static_assert(std::is_same<SetNode::value_type, int>::value, "node value_type");

        Set s = {1, 2, 3};

        // extract(key) hit and miss, extract(const_iterator)
        Set::node_type miss = s.extract(99);
        Set::node_type nh = s.extract(2);
        const SetNode& extracted = nh;
        std::printf("extract=%d %d %d %d\n",
                    (int)miss.empty(), (int)(bool)nh, extracted.value(), (int)s.size());

        // mutate value() and reinsert (hash recomputed)
        extracted.value() = 42;
        Set::insert_return_type ir1 = s.insert(static_cast<Set::node_type&&>(nh));
        std::printf("reinsert=%d %d %d %d %d\n",
                    (int)nh.empty(), (int)ir1.inserted, (int)(*ir1.position == 42),
                    (int)s.count(42), (int)s.count(2));

        // insert empty handle
        Set::insert_return_type ir_empty = s.insert(Set::node_type());
        std::printf("empty_ins=%d %d %d\n",
                    (int)ir_empty.inserted, (int)(ir_empty.position == s.end()),
                    (int)ir_empty.node.empty());

        // duplicate collision returns non-empty handle
        Set other = {3, 4};
        Set::node_type dup = other.extract(3);
        Set::insert_return_type ir_dup = s.insert(static_cast<Set::node_type&&>(dup));
        std::printf("dup=%d %d %d %d\n",
                    (int)ir_dup.inserted, (int)(!ir_dup.node.empty() && ir_dup.node.value() == 3),
                    (int)(ir_dup.position != s.end() && *ir_dup.position == 3),
                    (int)s.size());

        // insert(hint, node_type&&) success, empty, duplicate
        Set::node_type nh4 = other.extract(4);
        Set::iterator hi1 = s.insert(s.cbegin(), static_cast<Set::node_type&&>(nh4));
        Set::iterator hi_empty = s.insert(s.cbegin(), Set::node_type());
        Set::node_type nh_dup = static_cast<Set::node_type&&>(ir_dup.node);
        Set::iterator hi_dup = s.insert(s.cbegin(), static_cast<Set::node_type&&>(nh_dup));
        std::printf("hint=%d %d %d %d\n",
                    (int)(hi1 != s.end() && *hi1 == 4 && nh4.empty()),
                    (int)(hi_empty == s.end()),
                    (int)(hi_dup != s.end() && *hi_dup == 3 && !nh_dup.empty()),
                    (int)s.size());

        // node_type move ctor, move assign, member swap, ADL swap
        Set::node_type a = s.extract(s.find(1));
        Set::node_type b(static_cast<Set::node_type&&>(a));
        Set::node_type c;
        c = static_cast<Set::node_type&&>(b);
        c.swap(nh_dup);
        int sw1 = (int)(c.value() == 3 && nh_dup.value() == 1);
        using std::swap;
        swap(c, nh_dup);
        int sw2 = (int)(c.value() == 1 && nh_dup.value() == 3);
        SetNode empty;
        int was_empty = (int)(empty.empty() && !(bool)empty);
        c.swap(empty);
        int swapped_empty = (int)(c.empty() && (bool)empty && empty.value() == 1);
        std::printf("node_ops=%d %d %d %d %d %d\n",
                    (int)a.empty(), (int)b.empty(), sw1, sw2, was_empty, swapped_empty);

        // Put 1 back into s; nh_dup (3) drops cleanly at scope exit
        s.insert(static_cast<Set::node_type&&>(empty));

        // 4 merge overloads on unordered_set across different Hash2/Pred2
        AltSet alt_lval = {3, 10, 11};
        s.merge(alt_lval);
        int m1 = (int)(alt_lval.size() == 1 && alt_lval.count(3) == 1 &&
                       s.count(10) == 1 && s.count(11) == 1);

        s.merge(AltSet({10, 12}));
        int m2 = (int)(s.count(12) == 1 && s.size() == 7);

        AltMSet alt_mlval = {12, 13, 13, 14};
        s.merge(alt_mlval);
        int m3 = (int)(alt_mlval.size() == 2 && alt_mlval.count(12) == 1 &&
                       alt_mlval.count(13) == 1 && s.count(13) == 1 && s.count(14) == 1);

        s.merge(AltMSet({14, 15, 15}));
        int m4 = (int)(s.count(15) == 1 && s.size() == 10);
        std::printf("set_merge=%d %d %d %d\n", m1, m2, m3, m4);

        // unordered_multiset extract/insert + all 4 merge overloads
        typedef std::unordered_multiset<int, std::hash<int>, std::equal_to<int>, CountingAlloc<int> > MSet;
        MSet ms = {1, 1, 2};
        MSet::node_type mn = ms.extract(1);
        mn.value() = 2;
        MSet::iterator mi1 = ms.insert(static_cast<MSet::node_type&&>(mn));
        MSet::iterator mi_empty = ms.insert(MSet::node_type());
        MSet::node_type mn2 = ms.extract(ms.find(1));
        MSet::iterator mi2 = ms.insert(ms.cbegin(), static_cast<MSet::node_type&&>(mn2));
        std::printf("mset_nh=%d %d %d %d\n",
                    (int)(mi1 != ms.end() && *mi1 == 2 && mn.empty()),
                    (int)(mi_empty == ms.end()),
                    (int)(mi2 != ms.end() && mn2.empty()),
                    (int)(ms.size() == 3 && ms.count(2) == 2));

        AltMSet msrc = {2, 5};
        ms.merge(msrc);
        ms.merge(AltMSet({5, 6}));
        AltSet ssrc = {6, 7};
        ms.merge(ssrc);
        ms.merge(AltSet({7, 8}));
        std::printf("mset_merge=%d %d %d %d %d\n",
                    (int)msrc.empty(), (int)ssrc.empty(),
                    (int)ms.size(), (int)ms.count(5), (int)ms.count(7));
    }
    std::printf("alloc_balance=%d\n", g_alloc_balance);
    return 0;
}
