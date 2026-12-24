#include <cstdio>

enum Opaque : long long;
enum Opaque : long long { O_VALUE = 5000000000LL, O_NEG = -1 };
enum class ScopedOpaque : unsigned short;
enum class ScopedOpaque : unsigned short { S_VALUE = 60000 };
enum class ScopedInt : int;
enum class ScopedInt { S_INT = 3 };
enum CvBase : const int { CV_VALUE = 7 };

int main() {
    Opaque v = O_VALUE;
    std::printf("%lld %d\n", (long long)v, (int)(sizeof(Opaque) == sizeof(long long)));
    std::printf("%d %d\n", (int)O_NEG, (int)sizeof(ScopedOpaque));
    std::printf("%d %d %d\n", (int)sizeof(CvBase), CV_VALUE, (int)ScopedInt::S_INT);
    return 0;
}
