#include <cstdio>

static int events[16];
static int n = 0;

struct V {
    V(int x = 0) { events[n++] = 1; v = x; }
    virtual ~V() { events[n++] = 5; }
    virtual int get() { return v; }
    int v;
};

struct B1 : virtual V {
    B1() { events[n++] = 2; }
    ~B1() { events[n++] = 6; }
    int get() override { return v + 100; }
    int b1;
};

struct B2 : virtual V {
    B2() { events[n++] = 3; }
    ~B2() { events[n++] = 7; }
    int b2;
};

struct D : B1, B2 {
    D() : V(42) { events[n++] = 4; }
    ~D() { events[n++] = 8; }
    int d;
};

int main() {
    {
        D obj;
        obj.b1 = 1;
        obj.b2 = 2;
        obj.d = 3;
        B1* p1 = &obj;
        B2* p2 = &obj;
        V* pv = &obj;
        V* pv1 = static_cast<V*>(p1);
        V* pv2 = static_cast<V*>(p2);
        std::printf("%d %d %d %d %d %d\n",
            (int)(pv1 == pv2 && pv1 == pv),
            pv->get(),
            p1->get(),
            p2->v,
            obj.d,
            (int)(pv->v == 42));
    }
    for (int i = 0; i < n; ++i) std::printf("%d ", events[i]);
    std::printf("\n");
    return 0;
}
