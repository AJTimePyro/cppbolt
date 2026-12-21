#include <cstdio>
#include <deque>
#include <type_traits>

struct S {
    int x;
    S(int v = 0) : x(v) {}
};

int main() {
    int failures = 0;

    if (std::is_same<int* const, const int*>::value) ++failures;
    if (!std::is_const<int* const>::value) ++failures;
    if (!std::is_same<const int*, const int*>::value) ++failures;

    int x = 5;
    int* const p = &x;
    *p = 99;
    if (x != 99) ++failures;

    const int* q = &x;
    q = p;
    if (*q != 99) ++failures;

    std::deque<S> d;
    d.push_back(S(1));
    d.push_back(S(2));
    std::deque<S>::const_iterator cit = d.begin();
    if (cit->x != 1) ++failures;
    ++cit;
    if (cit->x != 2) ++failures;
    std::deque<S>::iterator it = d.begin();
    it->x = 7;
    if (d[0].x != 7) ++failures;

    std::deque<S>::const_iterator cit0 = d.cbegin();
    if (!(it == cit0) || (it != cit0)) ++failures;
    if (!(it < cit) || !(cit > it) || !(it <= cit) || !(cit >= it)) ++failures;
    if ((d.cend() - it) != 2 || (it - d.cend()) != -2) ++failures;

    std::printf("deque_const_iter=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
