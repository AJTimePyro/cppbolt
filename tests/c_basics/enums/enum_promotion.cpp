#include <cstdio>
#include <type_traits>

enum Big : long long { BIG = 5000000000LL };
enum U : unsigned int { UMAX = 0x80000000u };
enum Plain { P = 1 };
enum L : long { L1 = 1 };
enum UL : unsigned long { UL1 = 1 };
enum S : short { S1 = 1 };
enum SU : unsigned short { SU1 = 1 };
enum SC : unsigned char { SCV = 200 };

int pick(int) { return 1; }
int pick(long long) { return 2; }
int picku(int) { return 3; }
int picku(unsigned int) { return 4; }
int pickp(int) { return 5; }
int pickp(unsigned int) { return 6; }

int main() {
    std::printf("pick %d %d %d\n", pick(BIG), picku(UMAX), pickp(P));
    std::printf("plus %d %d %d %d\n", (int)std::is_same<decltype(+L1), long>::value,
                (int)std::is_same<decltype(+UL1), unsigned long>::value,
                (int)std::is_same<decltype(+S1), int>::value,
                (int)std::is_same<decltype(+SU1), int>::value);
    std::printf("plus2 %d %d\n", (int)std::is_same<decltype(+P), int>::value,
                (int)std::is_same<decltype(+SCV), int>::value);
    std::printf("cmp %d %d\n", UMAX > 0, BIG > 0);
    return 0;
}
