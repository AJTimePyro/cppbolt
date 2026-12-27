#include <cstdio>

template <class T>
struct V {
    virtual ~V() {}
    virtual T get() { return v; }
    T v;
};

template <class T>
struct B1 : virtual V<T> {
    T get() override { return this->v + T(100); }
    T b1;
};

template <class T>
struct B2 : virtual V<T> {
    T b2;
};

template <class T>
struct D : B1<T>, B2<T> {
    D() { this->v = T(42); }
    T d;
};

int main() {
    D<int> obj;
    obj.b1 = 1;
    obj.b2 = 2;
    obj.d = 3;
    B1<int>* p1 = &obj;
    B2<int>* p2 = &obj;
    V<int>* pv1 = static_cast<V<int>*>(p1);
    V<int>* pv2 = static_cast<V<int>*>(p2);
    std::printf("%d %d %d %d\n",
        (int)(pv1 == pv2 && pv1->v == 42),
        p1->get(),
        p1->b1,
        obj.d);
    return 0;
}
