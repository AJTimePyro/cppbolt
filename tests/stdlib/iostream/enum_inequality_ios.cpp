#include <cstdio>
#include <ios>

enum E { A = 0, B = 1 };

int main() {
    std::printf("%d %d %d\n", A == B, A != B, B > A);
    return 0;
}
