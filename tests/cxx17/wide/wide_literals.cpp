#include <cstdio>

static_assert(sizeof(L"wide") == 20, "wide literal size");
static_assert(sizeof(u"\u00e9") == 4, "u16 literal size");
static_assert(sizeof(U"\U0001F600") == 8, "u32 literal size");
static_assert(alignof(decltype(L'a')) == 4, "wide char align");
static_assert(alignof(decltype(u'a')) == 2, "u16 char align");
static_assert(alignof(decltype(U'a')) == 4, "u32 char align");

wchar_t gw[] = L"hi";
char16_t gu[] = u"hi";
const wchar_t* gp = L"hi";
const char16_t* gup = u"hi";

int main() {
    wchar_t w = L'a';
    wchar_t wi = 65;
    char16_t c16 = u'\u00e9';
    char32_t c32 = U'\U0001F600';
    const wchar_t* wp = L"hi";
    const char16_t* up = u"hi";
    const char32_t* cp = U"hi";
    wchar_t warr[] = L"hi";
    char16_t uarr[] = u"hi";
    const char16_t* astral = u"A\U0001F600B";
    char16_t astral_arr[] = u"A\U0001F600B";
    printf("%d %d %d %d %d %d %d %d %d %d %d %d %d\n",
        (int)sizeof(u"A\U0001F600B"),
        (int)(astral[1] == 0xD83D && astral[2] == 0xDE00 && astral[3] == u'B'),
        (int)(astral_arr[2] == 0xDE00 && astral_arr[3] == u'B' && astral_arr[4] == 0),
        (int)sizeof(L"wide"), (int)sizeof(u"\u00e9"), (int)sizeof(U"\U0001F600"),
        (int)w, (int)c16, (int)c32,
        (int)(wp[1] == L'i'), (int)(warr[0] == L'h' && warr[2] == 0),
        (int)(up[1] == u'i' && cp[1] == U'i' && uarr[0] == u'h'),
        (int)(gw[1] == L'i' && gu[0] == u'h' && wi == 65 && gp[1] == L'i' &&
              gup[0] == u'h'));
    return 0;
}
