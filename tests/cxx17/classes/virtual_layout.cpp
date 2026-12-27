#include <cstdio>

struct V {
    int v;
};

struct B1 : virtual V {
    int b1;
};

struct B2 : virtual V {
    int b2;
};

struct D : B1, B2 {
    int d;
};

struct Mid : virtual V {
    int m;
};

struct Deep : B1, Mid {
    int deep;
};

int main() {
    D obj;
    obj.v = 42;
    obj.b1 = 1;
    obj.b2 = 2;
    obj.d = 3;
    V* pv = &obj;
    B1* p1 = &obj;
    B2* p2 = &obj;
    Deep deep;
    deep.v = 9;
    V* dv = &deep;

    std::printf("%d %d %d %d\n",
        (int)(pv->v == 42 && obj.v == 42),
        (int)(p1->b1 == 1 && p2->b2 == 2 && obj.d == 3),
        (int)(pv == static_cast<V*>(&obj)),
        (int)(dv->v == 9 && deep.v == 9));
    return 0;
}
