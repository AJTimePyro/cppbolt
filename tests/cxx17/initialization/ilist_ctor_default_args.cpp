#include <cstdio>
#include <initializer_list>

struct S {
    int total;
    S(std::initializer_list<int> il, int extra = 7) : total(extra) {
        for (int v : il) {
            total += v;
        }
    }
};

int main() {
    S s{1, 2, 3};
    std::printf("braced=%d\n", s.total);
    S p({1, 2, 3});
    std::printf("paren=%d\n", p.total);
}
