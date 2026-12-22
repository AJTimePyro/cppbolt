#include <cstdio>

enum EBool : bool { B_FALSE = 0, B_TRUE = 1 };
enum EChar : char { C_A = 97 };
enum ESChar : signed char { SC_NEG = -1 };
enum EUChar : unsigned char { UC_BIG = 200 };
enum EShort : short { S_NEG = -2 };
enum EUShort : unsigned short { US_BIG = 60000 };
enum EInt : int { I_NEG = -3 };
enum EUInt : unsigned int { UI_BIG = 3000000000u };
enum ELong : long { L_SMALL = 4 };
enum EULong : unsigned long { UL_SMALL = 5 };
enum ELLong : long long { LL_BIG = 5000000000LL };
enum EULLong : unsigned long long { ULL_BIG = 10000000000ULL };
enum class EScoped { A = 1 };
enum class EScopedUChar : unsigned char { A = 255 };

struct WithBig {
    char c;
    ELLong e;
};
struct WithChar {
    char c;
    EUChar e;
};

int main() {
    std::printf("bool %d\n", (int)(sizeof(EBool) == sizeof(bool)));
    std::printf("char %d\n", (int)(sizeof(EChar) == sizeof(char)));
    std::printf("schar %d\n", (int)(sizeof(ESChar) == sizeof(signed char)));
    std::printf("uchar %d\n", (int)(sizeof(EUChar) == sizeof(unsigned char)));
    std::printf("short %d\n", (int)(sizeof(EShort) == sizeof(short)));
    std::printf("ushort %d\n", (int)(sizeof(EUShort) == sizeof(unsigned short)));
    std::printf("int %d\n", (int)(sizeof(EInt) == sizeof(int)));
    std::printf("uint %d\n", (int)(sizeof(EUInt) == sizeof(unsigned int)));
    std::printf("long %d\n", (int)(sizeof(ELong) == sizeof(long)));
    std::printf("ulong %d\n", (int)(sizeof(EULong) == sizeof(unsigned long)));
    std::printf("llong %d\n", (int)(sizeof(ELLong) == sizeof(long long)));
    std::printf("ullong %d\n", (int)(sizeof(EULLong) == sizeof(unsigned long long)));
    std::printf("align %d\n", (int)(alignof(ELLong) == alignof(long long)));
    std::printf("scoped %d\n", (int)(sizeof(EScoped) == sizeof(int)));
    std::printf("scoped_uchar %d\n", (int)(sizeof(EScopedUChar) == sizeof(unsigned char)));
    std::printf("pad_big %d\n", (int)(sizeof(WithBig) == 2 * sizeof(long long)));
    std::printf("pad_char %d\n", (int)(sizeof(WithChar) == 2));
    return 0;
}
