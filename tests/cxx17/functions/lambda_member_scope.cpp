#include <cstdio>
struct A {
    int x;
    A() : x(5) {}
    int g() { return 7; }
    int h() const { return 8; }
    int read_this() { auto l = [this]{ return x; }; return l(); }
    int read_copy() { auto l = [*this]{ return x; }; return l(); }
    int mutate_copy() { auto l = [*this]() mutable { x = 9; return x; }; int r = l(); return r * 10 + x; }
    int call_ref() { auto l = [&]{ return g(); }; return l(); }
    int call_val() const { auto l = [=]{ return h(); }; return l(); }
    int nested() { auto l = [&]{ auto m = [&]{ return g(); }; return m(); }; return l(); }
    int explicit_nested() { auto l = [this]{ auto m = [&]{ return g(); }; return m(); }; return l(); }
    int nested_this() { auto l = [&]{ auto m = [this]{ return x; }; return m(); }; return l(); }
    int nested_copy() { auto l = [&]{ auto m = [*this]() mutable { x = 9; return x; }; return m() * 10 + x; }; return l(); }
};
int main() {
    A a;
    std::printf("%d %d %d %d %d %d %d %d %d\n", a.read_this(), a.read_copy(),
                a.mutate_copy(), a.call_ref(), a.call_val(), a.nested(),
                a.explicit_nested(), a.nested_this(), a.nested_copy());
    return 0;
}
