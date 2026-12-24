#include <cstdio>
#include <functional>
#include <type_traits>

enum EBool : bool { B0 = 0 };
enum EChar : char { C0 = 1 };
enum ESChar : signed char { SC0 = -1 };
enum EUChar : unsigned char { UC0 = 200 };
enum EShort : short { S0 = -2 };
enum EUShort : unsigned short { US0 = 60000 };
enum EInt : int { I0 = -3 };
enum EUInt : unsigned int { UI0 = 3000000000u };
enum ELong : long { L0 = 4 };
enum EULong : unsigned long { UL0 = 5 };
enum ELLong : long long { LL0 = 5000000000LL };
enum EULLong : unsigned long long { ULL0 = 10000000000ULL };
enum Plain { P0 = 1 };
enum class Scoped { A = 1 };
enum class ScopedChar : unsigned char { A = 255 };

template <class _Tp, class _Up> void check_same(const char* name) {
    std::printf("%s %d\n", name,
                (int)std::is_same<typename std::underlying_type<_Tp>::type, _Up>::value);
}

template <class _Tp> void check_size(const char* name) {
    std::printf("%s %d\n", name,
                (int)(sizeof(typename std::underlying_type<_Tp>::type) == sizeof(_Tp)));
}

int main() {
    check_same<EBool, bool>("bool");
    check_same<EChar, char>("char");
    check_same<ESChar, signed char>("schar");
    check_same<EUChar, unsigned char>("uchar");
    check_same<EShort, short>("short");
    check_same<EUShort, unsigned short>("ushort");
    check_same<EInt, int>("int");
    check_same<EUInt, unsigned int>("uint");
    check_same<ELong, long>("long");
    check_same<EULong, unsigned long>("ulong");
    check_same<ELLong, long long>("llong");
    check_same<EULLong, unsigned long long>("ullong");
    check_same<Scoped, int>("scoped");
    check_same<ScopedChar, unsigned char>("scoped_uchar");

    check_size<Plain>("size_plain");
    check_size<ELLong>("size_llong");
    check_size<ScopedChar>("size_scoped_uchar");

    std::printf("enum %d %d %d\n", (int)std::is_enum<Plain>::value,
                (int)std::is_enum<int>::value, (int)std::is_enum<Scoped>::value);
    std::printf("signed %d %d\n",
                (int)std::is_signed<std::underlying_type_t<EUChar>>::value,
                (int)std::is_signed<std::underlying_type_t<ELLong>>::value);
    std::printf("make %d %d %d\n",
                (int)std::is_same<std::make_signed<EUChar>::type, signed char>::value,
                (int)std::is_same<std::make_unsigned<EInt>::type, unsigned int>::value,
                (int)std::is_same<std::make_signed<ScopedChar>::type, signed char>::value);
    std::printf("hash %d %d\n",
                (int)(std::hash<ELLong>{}(LL0) ==
                      std::hash<std::underlying_type_t<ELLong>>{}(LL0)),
                (int)(std::hash<Plain>{}(P0) == std::hash<std::underlying_type_t<Plain>>{}(P0)));
    return 0;
}
