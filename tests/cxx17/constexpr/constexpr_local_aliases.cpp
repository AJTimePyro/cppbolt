#include <cstdio>

constexpr int alias_using() {
    using X = int;
    X v = 3;
    return v;
}

constexpr int alias_typedef() {
    typedef int X;
    X v = 4;
    return v;
}

struct S {
    int v;
    constexpr S(int x) : v(x) {}
};

constexpr int alias_class() {
    using X = S;
    X s(5);
    return s.v;
}

constexpr int alias_array() {
    typedef int Arr[2];
    Arr a = {6, 7};
    return a[0] + a[1];
}

template <class T>
constexpr T alias_template_param(T base) {
    using X = T;
    X v = base;
    return v + 1;
}

constexpr int alias_nested_block() {
    int total = 0;
    {
        using X = int;
        X v = 8;
        total += v;
    }
    return total;
}

constexpr int alias_in_loop() {
    int total = 0;
    for (int i = 0; i < 3; ++i) {
        typedef int X;
        X v = i;
        total += v;
    }
    return total;
}

constexpr int alias_unused() {
    using X = long long;
    return 9;
}

int main() {
    std::printf("%d %d %d %d %d %d %d %d\n", alias_using(), alias_typedef(), alias_class(),
                alias_array(), alias_template_param(10), alias_nested_block(), alias_in_loop(),
                alias_unused());
}
