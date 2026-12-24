#include <cstdio>
#include <vector>

struct Pair {
    bool first;
    bool second;
};

struct X {
    bool b;
    X(std::vector<bool>& o) : b(o[0]) {}
};

void take_bool(bool b) {
    std::printf("take_bool=%d", b);
}
void take_int(int i) {
    std::printf("take_int=%d", i);
}

int main() {
    std::vector<bool> v;
    v.push_back(false);
    v.push_back(true);

    bool arr[2] = {v[0], v[1]};
    std::printf("arr=%d%d\n", arr[0], arr[1]);

    bool x{v[0]};
    std::printf("x=%d\n", x);

    Pair p{v[0], v[1]};
    std::printf("pair=%d%d\n", p.first, p.second);

    std::vector<bool> w{v[0], v[1]};
    std::printf("vec=%d%d\n", (bool)w[0], (bool)w[1]);

    take_bool({v[0]});
    std::printf("\n");

    int m = v[0] ? 1 : v[1];
    std::printf("ternary=%d\n", m);

    X xx(v);
    std::printf("meminit=%d\n", xx.b);

    bool* np = new bool(v[1]);
    std::printf("new=%d\n", *np);
    delete np;

    take_int(v[0]);
    std::printf("\n");

    std::printf("if=%d not=%d cast=%d eq=%d\n", v[1] ? 1 : 0, !v[0], (bool)v[1], v[0] == false);
}
