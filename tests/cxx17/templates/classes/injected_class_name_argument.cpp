#include <cstdio>

template <class T>
struct ptr {
    int value() { return 1; }
};

template <template <class> class TT>
struct take {
    int value() { return 2; }
};

template <class T>
struct base {
    typedef base self;
    typedef self other;
    typedef ptr<self> p;
    typedef ptr<other> chain;
    typedef ptr<base> direct;
    self* address;
    take<base> as_template;
};

int main() {
    base<int>::p a;
    base<int>::chain b;
    base<int>::direct c;
    base<int> d;
    d.address = &d;
    std::printf("%d %d %d %d %d\n", a.value(), b.value(), c.value(),
                d.address != 0, d.as_template.value());
    return 0;
}
