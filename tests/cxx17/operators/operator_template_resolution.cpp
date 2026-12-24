#include <cstdio>

struct A {
    int v;
};

struct Marker {
    int m;
};

template <class T>
Marker operator+(A& a, T) {
    Marker r = {a.v + 10};
    return r;
}

template <class T>
Marker operator-(A a, T& t) {
    Marker r = {a.v + t};
    return r;
}

struct Extractor {
    int seen;
    Extractor() : seen(0) {}
    Extractor& operator>>(int& out) {
        out = 42;
        seen = 1;
        return *this;
    }
};

int main() {
    A a = {1};
    int x = 2;
    Marker m1 = a + x;
    Marker m2 = a - x;
    Extractor e;
    int v = 0;
    e >> v;
    std::printf("%d %d %d %d\n", m1.m, m2.m, v, e.seen);
}
