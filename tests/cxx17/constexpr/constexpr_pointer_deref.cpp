#include <cstdio>

constexpr int gv = 1;
constexpr const int* p = &gv;
constexpr int deref() { return *p; }
static_assert(deref() == 1, "dereference a pointer constant");

struct S { int m; };
constexpr S s{5};
constexpr int S::* pm = &S::m;
static_assert((s.*pm) == 5, "member pointer dereference");

using Member = int S::*;
constexpr Member member() { return &S::m; }
static_assert(member() == &S::m, "member pointer returned from constexpr");

int main() { std::printf("%d %d\n", deref(), s.*pm); }
