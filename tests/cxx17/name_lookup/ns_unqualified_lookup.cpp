#include <cstdio>
namespace ns {
int f() { return 1; }
inline int g() { return f() + 1; }
struct S { static int h() { return g() + 1; } };
}
int main() { std::printf("%d %d\n", ns::g(), ns::S::h()); return 0; }
