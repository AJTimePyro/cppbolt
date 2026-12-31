#include <cstdint>
#include <cwchar>
#include <cstdio>

static_assert(sizeof(std::int8_t) == 1, "int8 size");
static_assert(sizeof(std::int16_t) == 2, "int16 size");
static_assert(sizeof(std::int32_t) == 4, "int32 size");
static_assert(sizeof(std::int64_t) == 8, "int64 size");
static_assert(sizeof(std::uint32_t) == 4, "uint32 size");
static_assert(sizeof(std::int_least16_t) == 2, "least16 size");
static_assert(sizeof(std::uint_least64_t) == 8, "uleast64 size");
static_assert(INT32_MIN == -2147483647 - 1, "INT32_MIN");
static_assert(UINT64_MAX == 18446744073709551615ULL, "UINT64_MAX");

int main() {
    std::uint32_t a = UINT32_C(4294967295);
    std::int64_t b = INT64_C(-5);
    std::intptr_t ip = 7;
    wchar_t buf[8];
    std::wmemcpy(buf, L"hi", 2);
    std::wmemset(buf + 2, L'!', 1);
    buf[3] = L'\0';
    std::mbstate_t st{};
    std::wint_t e = WEOF;
    printf("%d %d %d %d %d %d %d %d %d\n",
        (int)(sizeof(std::uintptr_t) == sizeof(void*)), (int)a == UINT32_MAX, (int)(b == -5),
        (int)ip, (int)std::wcslen(buf),
        (int)(std::wmemcmp(buf, L"hi!", 3) == 0),
        (int)(std::wmemchr(buf, L'!', 4) == buf + 2),
        (int)(e == (std::wint_t)-1),
        (int)(sizeof(st) > 0));
    return 0;
}
