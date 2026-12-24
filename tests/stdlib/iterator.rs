//! `<iterator>` category-dispatched `std::advance` and C++17 `[iterator.range]` checks.

use crate::common;
use common::run;

#[test]
fn advance_dispatches_by_iterator_category() -> Result<(), String> {
    let out = run(r#"
#include <algorithm>
#include <cstdio>
#include <detail/containers/hash_table.h>
#include <iterator>
#include <type_traits>
#include <vector>

struct ForwardIter {
    using iterator_category = std::forward_iterator_tag;
    using difference_type = std::ptrdiff_t;
    using value_type = int;
    using pointer = int*;
    using reference = int&;

    int* p;

    ForwardIter(int* ptr = nullptr) : p(ptr) {}
    int& operator*() const { return *p; }
    int* operator->() const { return p; }
    ForwardIter& operator++() { ++p; return *this; }
    ForwardIter operator++(int) { ForwardIter tmp(*this); ++p; return tmp; }
    bool operator==(const ForwardIter& o) const { return p == o.p; }
    bool operator!=(const ForwardIter& o) const { return p != o.p; }
};

struct BidirIter {
    using iterator_category = std::bidirectional_iterator_tag;
    using difference_type = std::ptrdiff_t;
    using value_type = int;
    using pointer = int*;
    using reference = int&;

    int* p;

    BidirIter(int* ptr = nullptr) : p(ptr) {}
    int& operator*() const { return *p; }
    BidirIter& operator++() { ++p; return *this; }
    BidirIter operator++(int) { BidirIter tmp(*this); ++p; return tmp; }
    BidirIter& operator--() { --p; return *this; }
    BidirIter operator--(int) { BidirIter tmp(*this); --p; return tmp; }
    bool operator==(const BidirIter& o) const { return p == o.p; }
    bool operator!=(const BidirIter& o) const { return p != o.p; }
};

struct RandomAccessIter {
    using iterator_category = std::random_access_iterator_tag;
    using difference_type = std::ptrdiff_t;
    using value_type = int;
    using pointer = int*;
    using reference = int&;

    int* p;
    int* jump_calls;

    RandomAccessIter(int* ptr = nullptr, int* jumps = nullptr) : p(ptr), jump_calls(jumps) {}
    int& operator*() const { return *p; }
    RandomAccessIter& operator++() { ++p; return *this; }
    RandomAccessIter& operator--() { --p; return *this; }
    RandomAccessIter& operator+=(std::ptrdiff_t n) {
        if (jump_calls) ++(*jump_calls);
        p += n;
        return *this;
    }
    bool operator==(const RandomAccessIter& o) const { return p == o.p; }
    bool operator!=(const RandomAccessIter& o) const { return p != o.p; }
};

int main() {
    int a[4] = {10, 20, 30, 40};
    int b[4] = {30, 10, 40, 20};
    int c[4] = {10, 20, 30, 99};

    // Forward-only wrapper (no operator--)
    ForwardIter fit(a);
    std::advance(fit, 0);
    int f0 = *fit;
    std::advance(fit, 2);
    int f2 = *fit;
    int f3 = *std::next(ForwardIter(a), 3);
    int f_perm_true = std::is_permutation(ForwardIter(a), ForwardIter(a + 4), ForwardIter(b));
    int f_perm_false = std::is_permutation(ForwardIter(a), ForwardIter(a + 4), ForwardIter(c));

    // __hash_iterator (forward-only)
    using Table = std::__hash_table<int, int, std::hash<int>, std::equal_to<int>,
                                    std::allocator<std::pair<const int, int>>>;
    using HashIter = Table::iterator;
    static_assert(std::is_same<HashIter, std::__hash_iterator<HashIter::__node_pointer>>::value,
                  "expected __hash_iterator");
    Table t1, t2, t3;
    t1.emplace(1, 10); t1.emplace(2, 20); t1.emplace(3, 30);
    t2.emplace(3, 30); t2.emplace(1, 10); t2.emplace(2, 20);
    t3.emplace(1, 10); t3.emplace(2, 20); t3.emplace(4, 40);
    HashIter hit = t1.begin();
    std::advance(hit, 2);
    int h_rem = (int)std::distance(hit, t1.end());
    int h_next_end = (std::next(t1.begin(), 3) == t1.end());
    int h_perm_true = std::is_permutation(t1.begin(), t1.end(), t2.begin());
    int h_perm_false = std::is_permutation(t1.begin(), t1.end(), t3.begin());

    // Bidirectional iterator forward and backward
    BidirIter bit(a);
    std::advance(bit, 3);
    int b3 = *bit;
    std::advance(bit, -2);
    int b1 = *bit;
    std::advance(bit, 0);
    int b1_same = *bit;

    // Random-access iterator uses operator+=
    int jumps = 0;
    RandomAccessIter rit(a, &jumps);
    std::advance(rit, 3);
    int r3 = *rit;
    std::advance(rit, -2);
    int r1 = *rit;

    // vector::iterator and raw pointers (mutable and const)
    std::vector<int> v = {5, 6, 7, 8};
    std::vector<int>::iterator vit = v.begin();
    std::advance(vit, 3);
    int v3 = *vit;
    std::advance(vit, -2);
    int v1 = *vit;

    int* p = a;
    std::advance(p, 3);
    int p3 = *p;
    std::advance(p, -2);
    int p1 = *p;

    const int* cp = a;
    std::advance(cp, 2);
    int cp2 = *cp;
    std::advance(cp, -1);
    int cp1 = *cp;

    std::printf("%d %d %d %d %d\n", f0, f2, f3, f_perm_true, f_perm_false);
    std::printf("%d %d %d %d\n", h_rem, h_next_end, h_perm_true, h_perm_false);
    std::printf("%d %d %d\n", b3, b1, b1_same);
    std::printf("%d %d %d\n", r3, r1, jumps);
    std::printf("%d %d %d %d %d %d\n", v3, v1, p3, p1, cp2, cp1);
    return 0;
}
"#)?;
    assert_eq!(
        out,
        "10 30 40 1 0\n1 1 1 0\n40 20 20\n40 20 2\n8 6 40 20 30 20\n"
    );
    Ok(())
}

#[test]
fn iterator_range_helpers_cover_containers_arrays_and_initializer_lists() -> Result<(), String> {
    let out = run(r#"
#include <cstdio>
#include <initializer_list>
#include <iterator>
#include <type_traits>
#include <vector>

int main() {
    std::vector<int> v = {1, 2, 3};
    const std::vector<int> cv = {4, 5, 6};
    std::vector<int> empty_v;
    int arr[3] = {7, 8, 9};
    const int carr[2] = {10, 11};
    std::initializer_list<int> il = {12, 13};
    std::initializer_list<int> empty_il;

    // crbegin / crend on vector and raw arrays match rbegin / rend
    int vr_sum = 0;
    for (auto it = std::crbegin(v); it != std::crend(v); ++it) vr_sum = vr_sum * 10 + *it;
    int vr_eq = (std::crbegin(cv) == cv.rbegin()) && (std::crend(cv) == cv.rend());

    int ar_sum = 0;
    for (auto it = std::crbegin(arr); it != std::crend(arr); ++it) ar_sum = ar_sum * 10 + *it;
    int ar_eq = (std::crbegin(arr).base() == std::rbegin(arr).base()) &&
                (std::crend(arr).base() == std::rend(arr).base());
    int car_sum = 0;
    for (auto it = std::crbegin(carr); it != std::crend(carr); ++it) car_sum = car_sum * 10 + *it;

    // size / empty / data
    static_assert(std::size(arr) == 3, "array size");
    static_assert(!std::empty(arr), "array empty");
    static_assert(std::is_same<decltype(std::data(v)), int*>::value, "vector data");
    static_assert(std::is_same<decltype(std::data(cv)), const int*>::value, "const vector data");
    static_assert(std::is_same<decltype(std::data(arr)), int*>::value, "array data");
    static_assert(std::is_same<decltype(std::data(carr)), const int*>::value, "const array data");
    static_assert(std::is_same<decltype(std::data(il)), const int*>::value, "il data");
    static_assert(noexcept(std::size(arr)), "size array noexcept");
    static_assert(noexcept(std::empty(arr)), "empty array noexcept");
    static_assert(noexcept(std::empty(il)), "empty il noexcept");
    static_assert(noexcept(std::data(arr)), "data array noexcept");
    static_assert(noexcept(std::data(il)), "data il noexcept");

    std::printf("%d %d %d %d %d\n", vr_sum, vr_eq, ar_sum, ar_eq, car_sum);
    std::printf("%d %d %d\n", (int)std::size(v), (int)std::size(empty_v), (int)std::size(arr));
    std::printf("%d %d %d %d %d\n",
                (int)std::empty(v), (int)std::empty(empty_v),
                (int)std::empty(arr), (int)std::empty(il), (int)std::empty(empty_il));
    std::printf("%d %d %d %d %d\n",
                *std::data(v), *std::data(cv), *std::data(arr), *std::data(carr), *std::data(il));
    return 0;
}
"#)?;
    assert_eq!(
        out,
        "321 1 987 1 120\n3 0 3\n0 1 0 0 1\n1 4 7 10 12\n"
    );
    Ok(())
}

#[test]
fn algorithm_header_compiles_with_detail_iterator_changes() -> Result<(), cppbolt::CompileError> {
    cppbolt::compile(
        r#"#include <algorithm>
int main() {
    int a[3] = {3, 1, 2};
    std::sort(a, a + 3);
    return a[0];
}"#,
    )?;
    Ok(())
}
