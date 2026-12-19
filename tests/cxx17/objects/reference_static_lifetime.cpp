#include <cstdio>

// A reference with static storage binds its referent once; a prvalue
// initializer lives in static storage for the lifetime of the reference.

struct C { const int& r; };
C g{7};

struct T {
    int v;
    T(int x) : v(x) { std::printf("T %d\n", v); }
    ~T() { std::printf("~T %d\n", v); }
};
struct H { const T& r; };
H h{T{9}};

int main() {
    std::printf("g=%d h=%d\n", g.r, h.r.v);
    static const int& s = 5;
    std::printf("s=%d\n", s);
    static const T& st = T{3};
    std::printf("st=%d\n", st.v);
    std::printf("s=%d st=%d\n", s, st.v);
    return 0;
}
