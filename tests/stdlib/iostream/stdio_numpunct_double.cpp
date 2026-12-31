#include <iomanip>
#include <iostream>
#include <locale>
#include <sstream>

// Custom numpunct facet imbued on cout itself: the stdio fast path must
// not bypass grouping/decimal-point conversion for doubles.
struct SemiPunct : std::numpunct<char> {
protected:
    char do_decimal_point() const override { return ';'; }
    char do_thousands_sep() const override { return '_'; }
    std::string do_grouping() const override { return "\3"; }
};

int main() {
    // Classic-locale control.
    std::cout << 0.15 << " " << 2.675 << " " << 1234567.891 << "\n";

    std::locale loc(std::locale::classic(), new SemiPunct);
    std::cout.imbue(loc);
    std::cout << 1234567 << "\n";
    std::cout << 1234567.5 << "\n";
    std::cout << std::fixed << std::setprecision(1) << 1234567.5 << "\n";
    std::cout << std::scientific << std::setprecision(2) << 1234567.0 << "\n";
    std::cout << std::defaultfloat;
    std::cout << std::setw(14) << 1234567.5 << "|\n";
    std::cout << std::hexfloat << 1.5 << "\n";
    std::cout << std::defaultfloat;

    // ostringstream control with the same facet.
    std::ostringstream os;
    os.imbue(loc);
    os << 1234567.5 << "\n";
    std::cout << "oss=" << os.str();
    return 0;
}
