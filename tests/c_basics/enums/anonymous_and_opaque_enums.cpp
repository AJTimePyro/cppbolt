#include <cstdio>

enum { PlainA = 1, PlainB };
enum : int { FixedA = 5, FixedB };

enum Opaque : int;
enum Opaque : int { Op = 9 };

enum Chars { CA = 'a', CB, CSize = sizeof(int) };

int main() {
    std::printf("%d %d %d %d %d %d %d %d\n", PlainA, PlainB, FixedA, FixedB, Op, CA, CB, CSize);
}
