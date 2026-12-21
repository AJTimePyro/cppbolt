#include <cstdio>

template <class T>
struct ptr {
    int value() { return 1; }
};

template <class T>
struct base {
    typedef base self;
    typedef ptr<ptr<self> > nested;
    typedef ptr<self*> pointer;
    typedef ptr<base<T> > direct;
};

int main() {
    base<int>::nested a;
    base<int>::pointer b;
    base<int>::direct c;
    std::printf("%d %d %d\n", a.value(), b.value(), c.value());
    return 0;
}
