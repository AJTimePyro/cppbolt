#include <cstdio>
#include <functional>
#include <initializer_list>
#include <memory>
#include <type_traits>
#include <unordered_set>
#include <vector>

struct CustomHash {
    std::size_t operator()(int x) const { return static_cast<std::size_t>(x * 3); }
};

struct CustomEq {
    bool operator()(int a, int b) const { return a == b; }
};

template <class T>
struct CustomAlloc {
    typedef T value_type;
    CustomAlloc() {}
    template <class U>
    CustomAlloc(const CustomAlloc<U>&) {}
    T* allocate(std::size_t n) { return static_cast<T*>(::operator new(n * sizeof(T))); }
    void deallocate(T* p, std::size_t) { ::operator delete(p); }
    template <class U>
    bool operator==(const CustomAlloc<U>&) const { return true; }
    template <class U>
    bool operator!=(const CustomAlloc<U>&) const { return false; }
};

int main() {
    int ok = 1;
    std::vector<int> v = {1, 2, 2, 3};
    CustomHash h;
    CustomEq eq;
    CustomAlloc<int> alloc;
    std::initializer_list<int> il = {4, 5, 5, 6};

    // 6 C++17 deduction guides for std::unordered_set
    std::unordered_set s1(v.begin(), v.end());
    typedef decltype(s1) S1;
    if (!std::is_same<S1, std::unordered_set<int> >::value || s1.size() != 3) ok = 0;

    std::unordered_set s2(il, 8, h, eq, alloc);
    typedef decltype(s2) S2;
    if (!std::is_same<S2::key_type, int>::value ||
        !std::is_same<S2::hasher, CustomHash>::value ||
        !std::is_same<S2::key_equal, CustomEq>::value ||
        !std::is_same<S2::allocator_type, CustomAlloc<int> >::value ||
        s2.size() != 3) ok = 0;

    std::unordered_set s3(v.begin(), v.end(), 8, alloc);
    typedef decltype(s3) S3;
    if (!std::is_same<S3, std::unordered_set<int, std::hash<int>, std::equal_to<int>, CustomAlloc<int> > >::value ||
        s3.size() != 3) ok = 0;

    std::unordered_set s4(v.begin(), v.end(), 8, h, alloc);
    typedef decltype(s4) S4;
    if (!std::is_same<S4, std::unordered_set<int, CustomHash, std::equal_to<int>, CustomAlloc<int> > >::value ||
        s4.size() != 3) ok = 0;

    std::unordered_set s5(il, 8, alloc);
    typedef decltype(s5) S5;
    if (!std::is_same<S5, std::unordered_set<int, std::hash<int>, std::equal_to<int>, CustomAlloc<int> > >::value ||
        s5.size() != 3) ok = 0;

    std::unordered_set s6(il, 8, h, alloc);
    typedef decltype(s6) S6;
    if (!std::is_same<S6, std::unordered_set<int, CustomHash, std::equal_to<int>, CustomAlloc<int> > >::value ||
        s6.size() != 3) ok = 0;

    // 6 C++17 deduction guides for std::unordered_multiset
    std::unordered_multiset ms1(v.begin(), v.end());
    typedef decltype(ms1) MS1;
    if (!std::is_same<MS1, std::unordered_multiset<int> >::value || ms1.size() != 4) ok = 0;

    std::unordered_multiset ms2(il, 8, h, eq, alloc);
    typedef decltype(ms2) MS2;
    if (!std::is_same<MS2::key_type, int>::value ||
        !std::is_same<MS2::hasher, CustomHash>::value ||
        !std::is_same<MS2::key_equal, CustomEq>::value ||
        !std::is_same<MS2::allocator_type, CustomAlloc<int> >::value ||
        ms2.size() != 4) ok = 0;

    std::unordered_multiset ms3(v.begin(), v.end(), 8, alloc);
    typedef decltype(ms3) MS3;
    if (!std::is_same<MS3, std::unordered_multiset<int, std::hash<int>, std::equal_to<int>, CustomAlloc<int> > >::value ||
        ms3.size() != 4) ok = 0;

    std::unordered_multiset ms4(v.begin(), v.end(), 8, h, alloc);
    typedef decltype(ms4) MS4;
    if (!std::is_same<MS4, std::unordered_multiset<int, CustomHash, std::equal_to<int>, CustomAlloc<int> > >::value ||
        ms4.size() != 4) ok = 0;

    std::unordered_multiset ms5(il, 8, alloc);
    typedef decltype(ms5) MS5;
    if (!std::is_same<MS5, std::unordered_multiset<int, std::hash<int>, std::equal_to<int>, CustomAlloc<int> > >::value ||
        ms5.size() != 4) ok = 0;

    std::unordered_multiset ms6(il, 8, h, alloc);
    typedef decltype(ms6) MS6;
    if (!std::is_same<MS6, std::unordered_multiset<int, CustomHash, std::equal_to<int>, CustomAlloc<int> > >::value ||
        ms6.size() != 4) ok = 0;

    std::printf("ctad=%d\n", ok);
    return ok ? 0 : 1;
}
