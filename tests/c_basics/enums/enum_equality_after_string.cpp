#include <cstdio>
#include <string>

enum E { A = 0, B = 1, H = 2000000000 };
enum class S { X = 0, Y = 1 };

enum F { F0 = 0, F1 = 1 };
bool operator==(F a, F b) { return a != b; }

int main() {
    std::string s("a");
    bool dead = (s == "b");
    (void)dead;
    std::printf("%d %d %d %d %d\n", A == B, A != B, A < B, H == A, H != A);
    std::printf("%d %d\n", S::X == S::Y, S::X != S::Y);
    std::printf("%d %d\n", F0 == F0, F0 == F1);
    return 0;
}
