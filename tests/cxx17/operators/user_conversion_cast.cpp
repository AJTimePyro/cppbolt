#include <cstdio>

struct BoolProxy {
    int v;
    operator bool() const { return v != 0; }
};

struct IntProxy {
    int v;
    operator bool() const { return v != 0; }
    operator int() const { return v; }
};

struct ExplicitLong {
    int v;
    explicit operator long() const { return static_cast<long>(v); }
};

struct BaseProxy {
    int v;
    BaseProxy(int x) : v(x) {}
    operator bool() const { return v != 0; }
};
struct DerivedProxy : BaseProxy {
    DerivedProxy(int x) : BaseProxy(x) {}
};

int main() {
    BoolProxy a = {1};
    IntProxy b = {3};
    ExplicitLong c = {4};
    std::printf("a=%d b=%d c=%ld\n", (int)a, (int)b, (long)c);
    DerivedProxy d = {5};
    std::printf("ctx=%d inherited=%d\n", a ? 1 : 0, (int)d);
}
