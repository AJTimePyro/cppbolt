#include <iostream>
#include <sstream>
#include <iomanip>
#include <locale>
#include <cstdio>

// Custom numpunct facet, consulted by insertion and extraction.
// Note: char(3), not '\3' - cppbolt lexes '\3' as '3'.
struct SemiPunct : std::numpunct<char> {
protected:
    char do_decimal_point() const override { return ';'; }
    char do_thousands_sep() const override { return '_'; }
    std::string do_grouping() const override { return std::string(1, char(3)); }
    std::string do_truename() const override { return "yes"; }
    std::string do_falsename() const override { return "no"; }
};

int main() {
    std::locale loc(std::locale::classic(), new SemiPunct);
    { std::ostringstream os; os.imbue(loc); os << 1234567; printf("[%s]\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << std::setw(12) << 1234567; printf("[%s]\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << std::setw(8) << std::internal << -1234; printf("[%s]\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << std::hex << std::showbase << 0x1234567; printf("[%s]\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << std::oct << 1234567; printf("[%s]\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << std::fixed << std::setprecision(1) << 1234567.5; printf("[%s]\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << std::scientific << std::setprecision(2) << 1234567.0; printf("[%s]\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << std::boolalpha << true << "|" << false; printf("[%s]\n", os.str().c_str()); }
    { std::istringstream is("1_234_567"); is.imbue(loc); long long v = 0; is >> v; printf("in_int=%lld ok=%d\n", v, (int)!is.fail()); }
    { std::istringstream is("1_234;5"); is.imbue(loc); double v = 0; is >> v; printf("in_dec=%f ok=%d\n", v, (int)!is.fail()); }
    { std::istringstream is("yes"); is.imbue(loc); bool v = false; is >> std::boolalpha >> v; printf("in_bool=%d ok=%d\n", (int)v, (int)!is.fail()); }
    { std::istringstream is("no"); is.imbue(loc); bool v = true; is >> std::boolalpha >> v; printf("in_bool2=%d ok=%d\n", (int)v, (int)!is.fail()); }
    { std::ostringstream os; os.imbue(loc); os << 1234567.5; printf("def=%s\n", os.str().c_str()); }
    { std::ostringstream os; os.imbue(loc); os << -1234567; printf("neg=%s\n", os.str().c_str()); }
    // Classic locale unchanged: empty grouping means no separators on
    // output and no separator skipping on input.
    { std::istringstream is("1,234"); long long v = 0; is >> v; printf("classic_comma=%lld ok=%d\n", v, (int)!is.fail()); }
    { std::ostringstream os; os << 1234567; printf("classic_out=[%s]\n", os.str().c_str()); }
    return 0;
}
