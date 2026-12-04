#include <compat/compiler/compiler.h>
#include <cstdio>
void f() _NOEXCEPT_(false) {}
void t() _NOEXCEPT_(true) {}
int main() { std::printf("%d %d\n", (int)noexcept(f()), (int)noexcept(t())); }
