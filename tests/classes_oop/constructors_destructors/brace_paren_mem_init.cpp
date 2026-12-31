#include <cstdio>
#include <string>
#include <vector>

struct Inner {
    int a;
    int b;
};

struct WithCtor {
    int v;
    WithCtor() : v(0) {}
    WithCtor(int x) : v(x) {}
};

// Brace mem-init of a vector member is list-initialization: the
// initializer_list constructor wins over the fill constructor.
struct BraceList {
    std::vector<int> v;
    BraceList() : v{1, 2} {}
};
struct BraceSingle {
    std::vector<int> v;
    BraceSingle() : v{42} {}
};
// Paren mem-init keeps constructor semantics: fill and size forms.
struct ParenFill {
    std::vector<int> v;
    ParenFill() : v(2, 65) {}
};
struct ParenSize {
    std::vector<int> v;
    ParenSize() : v(3) {}
};
struct BraceAggregate {
    Inner in;
    BraceAggregate() : in{1, 2} {}
};
struct BraceCtor {
    WithCtor w;
    BraceCtor() : w{5} {}
};
struct BraceString {
    std::string s;
    BraceString() : s{"hi"} {}
};
// NSDMI keeps its own (already correct) list-init shape.
struct NsdmiList {
    std::vector<int> v{1, 2};
};

struct VecBase {
    std::vector<int> v;
    VecBase() : v{3, 4} {}
};
struct DerivedVecBase : VecBase {
    DerivedVecBase() : VecBase{} {}
};

int main() {
    BraceList a;
    std::printf("brace12 size=%zu [%d,%d]\n", a.v.size(), a.v[0], a.v[1]);
    BraceSingle b;
    std::printf("brace42 size=%zu [%d]\n", b.v.size(), b.v[0]);
    ParenFill c;
    std::printf("fill size=%zu [%d,%d]\n", c.v.size(), c.v[0], c.v[1]);
    ParenSize d;
    std::printf("size3 size=%zu\n", d.v.size());
    BraceAggregate e;
    std::printf("agg in=%d,%d\n", e.in.a, e.in.b);
    BraceCtor f;
    std::printf("w=%d\n", f.w.v);
    BraceString g;
    std::printf("s=%s\n", g.s.c_str());
    NsdmiList h;
    std::printf("nsdmi size=%zu [%d,%d]\n", h.v.size(), h.v[0], h.v[1]);
    DerivedVecBase i;
    std::printf("basevec size=%zu [%d,%d]\n", i.v.size(), i.v[0], i.v[1]);
    return 0;
}
