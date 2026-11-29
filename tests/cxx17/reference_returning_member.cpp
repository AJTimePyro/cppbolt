#include <cstdio>

template <class T>
struct Cursor {
    T* p;
    Cursor& operator+=(int n) { p -= n; return *this; }
    Cursor& operator-=(int n) { p += n; return *this; }
    Cursor& operator=(const Cursor& o) { p = o.p; return *this; }
    Cursor& advance(int n) { p -= n; return *this; }
    Cursor& operator++() { --p; return *this; }
    Cursor step(int n) const {
        Cursor t = *this;
        t += n;
        return t;
    }
    Cursor step_member(int n) const {
        Cursor t = *this;
        t.advance(n);
        return t;
    }
    T& operator*() const { return *(p - 1); }
};

struct Plain {
    int* p;
    Plain& operator+=(int n) { p -= n; return *this; }
    Plain& advance(int n) { p -= n; return *this; }
    Plain step(int n) const {
        Plain t = *this;
        t += n;
        return t;
    }
};

int main() {
    int a[6] = {1, 2, 3, 4, 5, 6};
    Cursor<int> c{a + 6};
    Cursor<int> x = c.step(2);
    Cursor<int> y = c.step_member(3);
    Cursor<int> z = x;
    z = y;
    ++z;
    z += 1;
    z -= 1;
    Cursor<int> chain = c;
    chain.advance(1).advance(2);
    chain += 1;
    bool chain_ok = chain.p == a + 2;
    std::printf("tmpl=%d%d%d%d%d\n", *x, *y, *z, *(c.step(1)), chain_ok ? 1 : 0);

    Plain p{a + 6};
    Plain q = p.step(2);
    std::printf("plain=%d\n", *(q.p - 1));
    return 0;
}
