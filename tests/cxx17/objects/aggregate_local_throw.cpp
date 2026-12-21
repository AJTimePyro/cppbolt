#include <cstdio>

struct Box {
    int v;
    Box(int n) : v(n) {
        std::printf("+%d ", v);
        if (v == 2) throw 9;
    }
    Box(const Box& o) : v(o.v) { std::printf("c%d ", v); }
    ~Box() { std::printf("-%d ", v); }
};

struct Row {
    Box a;
    Box b;
};

struct Outer {
    Row r;
    Box c;
};

struct B {
    int x;
    ~B() { std::printf("~B(%d) ", x); }
};

struct D : B {
    Box b;
};

int main() {
    try {
        Row row{Box(1), Box(2)};
    } catch (int e) {
        std::printf("c1=%d ", e);
    }
    try {
        Outer o{{Box(3), Box(4)}, Box(2)};
    } catch (int e) {
        std::printf("c2=%d ", e);
    }
    {
        Row ok{Box(5), Box(6)};
        std::printf("ok=%d,%d ", ok.a.v, ok.b.v);
    }
    try {
        Row arr[2] = {{Box(7), Box(8)}, {Box(9), Box(2)}};
    } catch (int e) {
        std::printf("c3=%d ", e);
    }
    try {
        D d{{1}, Box(2)};
        std::printf("d=%d,%d ", d.x, d.b.v);
    } catch (int e) {
        std::printf("c4=%d ", e);
    }
    std::printf("end\n");
    return 0;
}
