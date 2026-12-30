// A constructor forwarding its initializer_list parameter to a member
// (`v(il)`) passes the list itself, not the list as one element.
#include <cstdio>
#include <string>
#include <vector>

struct Ints {
    std::vector<int> v;
    Ints(std::initializer_list<int> il) : v(il) {}
};
struct Strs {
    std::vector<std::string> v;
    Strs(std::initializer_list<std::string> il) : v(il) {}
};
struct Holder {
    Ints c;
    Holder() : c{7, 8} {}
};
struct BraceMember {
    std::vector<int> v;
    BraceMember() : v{1, 2} {}
};
struct Nested {
    std::vector<std::initializer_list<int>> v;
    Nested(std::initializer_list<int> il) : v{il} {}
};

int main() {
    Ints a{1, 2, 3};
    std::printf("ints %zu %d %d %d\n", a.v.size(), a.v[0], a.v[1], a.v[2]);
    Strs b{"hi", "yo"};
    std::printf("strs %zu %s %s\n", b.v.size(), b.v[0].c_str(), b.v[1].c_str());
    std::initializer_list<int> il = {4, 5};
    Ints c(il);
    std::printf("var %zu %d %d\n", c.v.size(), c.v[0], c.v[1]);
    std::vector<int> direct(il);
    std::printf("direct %zu %d %d\n", direct.size(), direct[0], direct[1]);
    Holder h;
    std::printf("holder %zu %d %d\n", h.c.v.size(), h.c.v[0], h.c.v[1]);
    BraceMember e;
    std::printf("brace %zu %d %d\n", e.v.size(), e.v[0], e.v[1]);
    Nested n(il);
    std::printf("nested %zu %zu\n", n.v.size(), n.v[0].size());
    return 0;
}
