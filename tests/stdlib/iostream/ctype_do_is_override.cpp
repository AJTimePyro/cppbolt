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

// Divergence: libstdc++ rejects this char form (its ctype<char>
// specialization does not override the abstract base's do_is), while
// libc++ and cppbolt dispatch through the template base.
struct CharFacet : std::ctype<char> {
protected:
    bool do_is(std::ctype<char>::mask m, char c) const override {
        return m == std::ctype<char>::alpha;
    }
};

struct UnqualifiedFacet : std::ctype<wchar_t> {
protected:
    bool do_is(mask m, wchar_t c) const override {
        return m == std::ctype<wchar_t>::alpha;
    }
};

int main() {
    WideFacet wide;
    CharFacet narrow;
    UnqualifiedFacet unq;
    std::locale wide_loc(std::locale::classic(), new WideFacet);
    const std::ctype<wchar_t>& facet =
        std::use_facet<std::ctype<wchar_t>>(wide_loc);
    printf("wide alpha=%d digit=%d facet_alpha=%d facet_digit=%d\n",
           (int)wide.is(std::ctype<wchar_t>::alpha, L'a'),
           (int)wide.is(std::ctype<wchar_t>::digit, L'1'),
           (int)facet.is(std::ctype<wchar_t>::alpha, L'a'),
           (int)facet.is(std::ctype<wchar_t>::digit, L'1'));
    printf("char alpha=%d digit=%d upper=%d unq_alpha=%d\n",
           (int)narrow.is(std::ctype<char>::alpha, 'a'),
           (int)narrow.is(std::ctype<char>::digit, '1'),
           (int)narrow.is(std::ctype<char>::upper, 'A'),
           (int)unq.is(std::ctype<wchar_t>::alpha, L'a'));
    return 0;
}
