#include <iostream>
#include <string>

typedef std::string Str;

std::string make() { return "f"; }

struct BraceNested {
    std::string s;
    BraceNested() : s{std::string("yo")} {}
};
struct ParenNested {
    std::string s;
    ParenNested() : s(std::string("yo")) {}
};
struct PlainBrace {
    std::string s;
    PlainBrace() : s{"hi"} {}
};
struct TypedefNested {
    std::string s;
    TypedefNested() : s(Str("hi")) {}
};
struct FromFunction {
    std::string s;
    FromFunction() : s(make()) {}
};

int main() {
    BraceNested a;
    ParenNested b;
    PlainBrace c;
    TypedefNested d;
    FromFunction e;
    std::cout << a.s << b.s << c.s << d.s << e.s << "\n";
}
