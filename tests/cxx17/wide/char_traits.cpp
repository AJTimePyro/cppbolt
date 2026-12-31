#include <string>
#include <cstdio>
#include <type_traits>

static_assert(std::is_same<std::char_traits<wchar_t>::int_type, std::wint_t>::value, "wchar int_type");
static_assert(sizeof(std::char_traits<char16_t>::int_type) == 2, "char16 int_type size");
static_assert(sizeof(std::char_traits<char32_t>::int_type) == 4, "char32 int_type size");
static_assert(sizeof(std::char_traits<char>::off_type) == 8, "off_type size");
static_assert(std::is_same<std::char_traits<char>::pos_type,
                           std::char_traits<wchar_t>::pos_type>::value, "pos_type same");
static_assert(std::is_same<std::char_traits<char>::state_type, std::mbstate_t>::value, "state_type");

int main() {
    std::char_traits<char>::pos_type pdef;
    std::mbstate_t st{};
    pdef.state(st);
    std::char_traits<char>::pos_type p(3);
    std::char_traits<wchar_t>::pos_type q = p;
    q += 2;
    wchar_t wb[6];
    std::char_traits<wchar_t>::copy(wb, L"hi!", 4);
    wchar_t mv[6];
    std::char_traits<wchar_t>::assign(mv, 3, L'x');
    mv[3] = L'\0';
    std::char_traits<wchar_t>::move(mv + 1, mv, 3);
    char16_t ub[6];
    std::char_traits<char16_t>::assign(ub, 3, u'x');
    ub[3] = u'\0';
    char32_t cb[6];
    std::char_traits<char32_t>::copy(cb, U"ab", 3);
    printf("%d %d %d %d %d %d %d %d %d %d %d\n",
        (int)pdef, (int)(p - pdef), (int)(sizeof(pdef.state()) > 0),
        (int)(p == std::char_traits<char>::pos_type(3)), (int)q,
        (int)std::char_traits<wchar_t>::length(wb),
        (int)std::char_traits<char16_t>::length(ub),
        (int)std::char_traits<char32_t>::compare(U"ab", U"aa", 2),
        (int)(std::char_traits<char16_t>::find(ub, 3, u'x') == ub),
        (int)std::char_traits<wchar_t>::to_int_type(L'a'),
        (int)std::char_traits<char32_t>::eq_int_type(std::char_traits<char32_t>::eof(),
                                                     std::char_traits<char32_t>::eof()),
        (int)(mv[1] == L'x' && mv[3] == L'x' && cb[1] == U'b'));
    return 0;
}
