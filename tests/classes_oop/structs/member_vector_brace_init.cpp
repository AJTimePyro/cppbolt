#include <iostream>
#include <string>
#include <vector>

struct MemInit {
    std::vector<std::string> v;
    MemInit() : v{std::string("hi")} {}
};
struct NsdmiInit {
    std::vector<std::string> v{std::string("yo")};
};
struct NsdmiList {
    std::vector<std::string> v{"a", "b"};
};
struct SizeInit {
    std::vector<std::string> v;
    SizeInit() : v(2) {}
};
struct LiteralInit {
    std::vector<std::string> v;
    LiteralInit() : v{"hi"} {}
};

int main() {
    MemInit a;
    NsdmiInit b;
    NsdmiList c;
    SizeInit d;
    LiteralInit e;
    std::cout << a.v.size() << a.v[0] << b.v.size() << b.v[0] << c.v.size() << c.v[1]
              << d.v.size() << e.v.size() << e.v[0] << "\n";
}
