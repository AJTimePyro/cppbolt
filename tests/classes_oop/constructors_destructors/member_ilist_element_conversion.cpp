#include <cstdio>
#include <string>
#include <vector>

// Brace mem-init of a vector member whose elements need a converting
// constructor: elements must be converted to the element type, as in
// local list-initialization.
struct MemberStrings {
    std::vector<std::string> v;
    MemberStrings() : v{"hi", "yo"} {}
};
struct MemberInts {
    std::vector<int> v;
    MemberInts() : v{1, 2} {}
};
struct Elem {
    Elem(const char* s) : s(s) {}
    const char* s;
};
struct MemberElems {
    std::vector<Elem> v;
    MemberElems() : v{"a", "b"} {}
};
struct MemberStringVars {
    std::vector<std::string> v;
    MemberStringVars(std::string a, std::string b) : v{a, b} {}
};
// NSDMI keeps its own (already correct) list-init shape.
struct NsdmiStrings {
    std::vector<std::string> v{"hi", "yo"};
};
// Brace base-init through an ordinary constructor (control).
struct BasePair {
    int a;
    int b;
    BasePair(int x, int y) : a(x), b(y) {}
};
struct DerivedPair : BasePair {
    DerivedPair() : BasePair{3, 4} {}
};

int main() {
    MemberStrings a;
    std::printf("strings size=%zu [%s,%s]\n", a.v.size(), a.v[0].c_str(),
                a.v[1].c_str());
    MemberInts b;
    std::printf("ints size=%zu [%d,%d]\n", b.v.size(), b.v[0], b.v[1]);
    MemberElems c;
    std::printf("elems size=%zu [%s,%s]\n", c.v.size(), c.v[0].s, c.v[1].s);
    MemberStringVars d("hi", "yo");
    std::printf("vars size=%zu [%s,%s]\n", d.v.size(), d.v[0].c_str(),
                d.v[1].c_str());
    NsdmiStrings e;
    std::printf("nsdmi size=%zu [%s,%s]\n", e.v.size(), e.v[0].c_str(),
                e.v[1].c_str());
    DerivedPair f;
    std::printf("basepair %d,%d\n", f.a, f.b);
    return 0;
}
