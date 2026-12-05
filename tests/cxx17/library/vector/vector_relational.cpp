#include <cstdio>
#include <vector>
#include <algorithm>

template <class C> static bool eq_through(const C& a, const C& b) { return a == b; }
template <class C> static bool lt_through(const C& a, const C& b) { return a < b; }

int main() {
    std::vector<bool> e0, e1;
    std::vector<bool> a{true, false, true, false};
    std::vector<bool> b{true, false, true, true};
    std::vector<bool> c{true, false, true};
    std::vector<bool> d{false, false, true, false};
    std::vector<bool> f{true, false, false, false};

    bool eq = (e0 == e1) && (a == a) && !(a == b) && !(a == c) && !(a == d);
    bool ne = !(e0 != e1) && !(a != a) && (a != b) && (a != c) && (a != d);
    bool lt = !(e0 < e1) && !(a < a) && (a < b) && (c < a) && (d < a) && (f < a);
    bool gt = !(e0 > e1) && !(a > a) && (b > a) && (a > c) && (a > d) && (a > f);
    bool le = (e0 <= e1) && (a <= a) && (a <= b) && (c <= a) && !(b <= a);
    bool ge = (e0 >= e1) && (a >= a) && (b >= a) && (a >= c) && !(a >= b);

    bool templated = eq_through(a, a) && !eq_through(a, b)
        && lt_through(a, b) && !lt_through(b, a);
    bool qualified = std::operator==(a, a) && std::operator<(a, b);
    bool algorithms = !std::equal(a.begin(), a.end(), b.begin())
        && std::lexicographical_compare(a.begin(), a.end(), b.begin(), b.end());

    std::printf("rel=%d%d%d%d%d%d\n", eq, ne, lt, gt, le, ge);
    std::printf("extra=%d%d%d\n", templated, qualified, algorithms);

    std::vector<int> i0, i1;
    std::vector<int> i1b{1}, i2{2};
    std::printf("primary=%d%d\n",
        (i0 == i1) && !(i0 != i1) && !(i0 < i1) && (i0 <= i1),
        (i1b < i2) && (i2 > i1b) && (i1b <= i2) && (i2 >= i1b));
    return 0;
}
