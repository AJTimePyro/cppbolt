#include <cstdio>
#include <vector>

struct reference {
    bool* p;
    operator bool() const { return *p; }
    reference& operator=(bool v) {
        *p = v;
        return *this;
    }
};

struct B {
    bool data[2] = {false, true};
    reference operator[](int i) { return reference{&data[i]}; }
};

struct Pair {
    bool first;
    bool second;
};

struct X {
    bool b;
    X(B& o) : b(o[0]) {}
};

void take_bool(bool b) {
    std::printf("take_bool=%d", b);
}
void take_int(int i) {
    std::printf("take_int=%d", i);
}

int main() {
    B bb;

    bool arr[2] = {bb[0], bb[1]};
    std::printf("arr=%d%d\n", arr[0], arr[1]);

    bool x{bb[0]};
    std::printf("x=%d\n", x);

    Pair p{bb[0], bb[1]};
    std::printf("pair=%d%d\n", p.first, p.second);

    std::vector<bool> v{bb[0], bb[1]};
    std::printf("vec=%d%d\n", (bool)v[0], (bool)v[1]);

    take_bool({bb[0]});
    std::printf("\n");

    int m = bb[0] ? 1 : bb[1];
    std::printf("ternary=%d\n", m);

    X xx(bb);
    std::printf("meminit=%d\n", xx.b);

    bool* np = new bool(bb[1]);
    std::printf("new=%d\n", *np);
    delete np;

    take_int(bb[0]);
    std::printf("\n");

    // Contexts that already work, kept as controls.
    if (bb[1]) std::printf("if=1 ");
    std::printf("andor=%d%d not=%d cast=%d direct=%d eq=%d\n", bb[0] && bb[1], bb[0] || bb[1],
                !bb[0], (bool)bb[1], bool(bb[1]), bb[0] == false);
}
