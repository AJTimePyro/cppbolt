#include <sstream>
#include <cstdio>
struct UpF : std::ctype<char> {
    char do_widen(char c) const override { return (c >= 'a' && c <= 'z') ? (char)(c - 32) : c; }
};
int main(){
    std::locale loc(std::locale::classic(), new UpF);
    printf("via_loc_widen=%c via_classic_widen=%c is_b=%d\n",
        std::use_facet<std::ctype<char>>(loc).widen('b'),
        std::use_facet<std::ctype<char>>(std::locale::classic()).widen('b'),
        (int)std::use_facet<std::ctype<char>>(loc).is(std::ctype<char>::alpha, 'b'));
    std::ostringstream oss;
    oss.imbue(loc);
    oss << 'a';
    printf("oss=[%s]\n", oss.str().c_str());
    std::locale combined = std::locale::classic().combine<std::ctype<char>>(loc);
    printf("combined_widen=%c\n", std::use_facet<std::ctype<char>>(combined).widen('c'));
    return 0;
}
