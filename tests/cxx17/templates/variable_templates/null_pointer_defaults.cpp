#include <stdio.h>

constexpr int* np = nullptr;

template <int* P = np> struct FromConst { static constexpr int v = 0; };
template <> struct FromConst<nullptr> { static constexpr int v = 1; };

template <int* P> struct FromCast { static constexpr int v = 0; };
template <> struct FromCast<nullptr> { static constexpr int v = 1; };

struct S { int m; };
template <int S::* PM = nullptr> struct MemberDefault {
    static constexpr int v = (PM == nullptr) ? 1 : 0;
};

int gv = 7;
template <int* P = nullptr> struct PointerDefault {
    static constexpr int v = (P == nullptr) ? 1 : 0;
};
static_assert(PointerDefault<>::v == 1);
static_assert(PointerDefault<&gv>::v == 0);
static_assert(MemberDefault<>::v == 1);
static_assert(MemberDefault<&S::m>::v == 0);

int main() {
    printf("%d %d %d\n", FromConst<>::v, FromCast<(int*)0>::v, PointerDefault<>::v);
}
