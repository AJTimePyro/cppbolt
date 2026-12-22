#include <cstdio>

enum Small : unsigned char { S_BIG = 200, S_ZERO = 0 };
enum SignedSmall : signed char { SN_NEG = -100 };
enum Short : short { SH_NEG = -30000 };
enum UShort : unsigned short { USH_BIG = 60000 };
enum Plain { P_ONE = 1, P_NEG = -1 };

struct Packed {
    Small s;
    SignedSmall n;
    char c;
};

int main() {
    Small s = S_BIG;
    std::printf("small %d %u %d\n", (int)s, (unsigned)s, (int)sizeof(s));
    SignedSmall n = SN_NEG;
    std::printf("signed_small %d\n", (int)n);
    Short sh = SH_NEG;
    std::printf("short %d\n", (int)sh);
    UShort ush = USH_BIG;
    std::printf("ushort %d\n", (int)ush);
    std::printf("plain %d %d %d\n", (int)P_ONE, (int)P_NEG, (int)sizeof(Plain));

    Packed p{S_BIG, SN_NEG, 'x'};
    std::printf("packed %d %d %d %d\n", (int)p.s, (int)p.n, (int)p.c, (int)sizeof(Packed));

    Small arr[3] = {S_BIG, S_ZERO, S_BIG};
    std::printf("array %d %d %d\n", (int)arr[0], (int)arr[1], (int)arr[2]);

    s = S_ZERO;
    std::printf("assign %d\n", (int)s);
    s = (Small)42;
    std::printf("cast %d\n", (int)s);
    return 0;
}
