#include <iostream>
#include <string>

struct CopyInit {
    std::string s = "hi";
};
struct BraceInit {
    std::string s{"yo"};
};
struct NestedInit {
    std::string s{std::string("!")};
};
struct ScalarBrace {
    int n{5};
};
struct MemInit {
    std::string s;
    MemInit() : s{"mem"} {}
};

int main() {
    CopyInit a;
    BraceInit b;
    NestedInit c;
    ScalarBrace d;
    MemInit e;
    std::cout << a.s << b.s << c.s << d.n << e.s << "\n";
}
