#include <locale>
#include <cstdio>

// Qualified-spelling do_is overrides: the parameter is spelled
// ctype<CharT>::mask while the base declares the substituted _Mask
// enum. Virtual identity must canonicalize the typedef so the
// override lands in the base slot.
struct WideFacet : std::ctype<wchar_t> {
protected:
    bool do_is(typename std::ctype<wchar_t>::mask m, wchar_t c) const override {
        return m == std::ctype<wchar_t>::alpha;
    }
};

// The ctype<char> single-char do_is override form is rejected (see
// tests/negative/ctype_char_do_is_override.cpp): neither libc++ nor
// libstdc++ has that virtual on the char specialization.
struct UnqualifiedFacet : std::ctype<wchar_t> {
protected:
    bool do_is(mask m, wchar_t c) const override {
        return m == std::ctype<wchar_t>::alpha;
    }
};

int main() {
    WideFacet wide;
    UnqualifiedFacet unq;
    std::locale wide_loc(std::locale::classic(), new WideFacet);
    const std::ctype<wchar_t>& facet =
        std::use_facet<std::ctype<wchar_t>>(wide_loc);
    printf("wide alpha=%d digit=%d facet_alpha=%d facet_digit=%d\n",
           (int)wide.is(std::ctype<wchar_t>::alpha, L'a'),
           (int)wide.is(std::ctype<wchar_t>::digit, L'1'),
           (int)facet.is(std::ctype<wchar_t>::alpha, L'a'),
           (int)facet.is(std::ctype<wchar_t>::digit, L'1'));
    printf("unq_alpha=%d char_classic_alpha=%d\n",
           (int)unq.is(std::ctype<wchar_t>::alpha, L'a'),
           (int)std::use_facet<std::ctype<char>>(std::locale::classic())
               .is(std::ctype<char>::alpha, 'a'));
    return 0;
}
