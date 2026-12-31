#include <cstdio>

static_assert(sizeof(wchar_t) == 4, "wchar_t size");
static_assert(sizeof(char16_t) == 2, "char16_t size");
static_assert(sizeof(char32_t) == 4, "char32_t size");
static_assert(alignof(wchar_t) == 4, "wchar_t alignment");
static_assert(alignof(char16_t) == 2, "char16_t alignment");
static_assert(alignof(char32_t) == 4, "char32_t alignment");

typedef wchar_t W;
typedef char16_t C16;
typedef char32_t C32;

struct Wide {
    wchar_t w;
    char16_t c;
    char32_t c32;
};

int main() {
    W w;
    C16 c;
    C32 c32;
    printf("%d %d %d %d\n",
        (int)sizeof(w), (int)sizeof(c), (int)sizeof(c32), (int)sizeof(Wide));
    return 0;
}
