struct S { int m; };
constexpr int S::* pm = &S::m;
static_assert(pm == nullptr, "member pointer is not null");
int main() {}
