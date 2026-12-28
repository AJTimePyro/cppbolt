#include <sstream>
#include <cstdio>
struct UpF : std::ctype<char> {
    char do_widen(char c) const override { return (c >= 'a' && c <= 'z') ? (char)(c - 32) : c; }
};
struct UpWF : std::ctype<wchar_t> {
    wchar_t do_widen(char c) const override { return (wchar_t)(c - 32); }
};
int main(){
    std::locale loc(std::locale::classic(), new UpF);
    printf("via_loc_widen=%c via_classic_widen=%c is_b=%d\n",
        std::use_facet<std::ctype<char>>(loc).widen('b'),
        std::use_facet<std::ctype<char>>(std::locale::classic()).widen('b'),
        (int)std::use_facet<std::ctype<char>>(loc).is(std::ctype<char>::alpha, 'b'));
    std::ostringstream oss;
    oss.imbue(loc);
    // char-stream insertion bypasses ctype widening (libc++ char
    // specializations write raw), for chars and formatted numbers alike.
    oss << 'a';
    oss << std::hex << 255;
    oss << std::dec << ' ' << std::boolalpha << true << ' ' << nullptr;
    printf("oss=[%s]\n", oss.str().c_str());
    std::locale combined = std::locale::classic().combine<std::ctype<char>>(loc);
    printf("combined_widen=%c\n", std::use_facet<std::ctype<char>>(combined).widen('c'));
    // Wide streams still widen narrow text through ctype<wchar_t>.
    std::wostringstream woss;
    woss << 'a';
    printf("woss_code=%d\n", (int)woss.str()[0]);
    std::locale wloc(std::locale::classic(), new UpWF);
    std::wostringstream woss2;
    woss2.imbue(wloc);
    woss2 << 'a';
    printf("woss2_code=%d\n", (int)woss2.str()[0]);
    return 0;
}
