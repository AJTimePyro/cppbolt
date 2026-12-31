// Brace base mem-init through an initializer_list constructor:
// elements must reach the base as one converted list, not flattened.
#include <cstdio>
#include <string>
#include <vector>

struct StrBase {
    int n;
    StrBase(std::initializer_list<std::string> il) : n(static_cast<int>(il.size())) {}
};
struct StrDerived : StrBase {
    StrDerived() : StrBase{"hi", "yo"} {}
};
struct IntBase {
    int n;
    int first;
    IntBase(std::initializer_list<int> il)
        : n(static_cast<int>(il.size())), first(il.size() ? *il.begin() : 0) {}
};
struct IntDerived : IntBase {
    IntDerived() : IntBase{1, 2, 3} {}
};
struct VecDerived : std::vector<int> {
    VecDerived() : std::vector<int>{1, 2} {}
};
struct Ordinary {
    int x;
    Ordinary(int a) : x(a) {}
};
struct OrdinaryDerived : Ordinary {
    OrdinaryDerived() : Ordinary{7} {}
};
struct MemberControl {
    std::vector<int> v;
    MemberControl() : v{1, 2} {}
};

int main() {
    StrDerived a;
    std::printf("str %d\n", a.n);
    IntDerived b;
    std::printf("int %d %d\n", b.n, b.first);
    VecDerived c;
    std::printf("vec %zu %d %d\n", c.size(), c[0], c[1]);
    OrdinaryDerived d;
    std::printf("ordinary %d\n", d.x);
    MemberControl e;
    std::printf("member %zu %d %d\n", e.v.size(), e.v[0], e.v[1]);
    return 0;
}
