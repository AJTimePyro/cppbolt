#include <cstdio>

constexpr int twice(int n) { return n * 2; }
template<int N> struct T { static constexpr int v = N; };

struct S {
    int value;
    constexpr S(int n) : value(n) {}
};

int check() {
    constexpr int n = 3;
    static_assert(n == 3, "local constexpr");
    static_assert(twice(n) == 6, "call with local constant");

    {
        constexpr int n = 5;
        static_assert(n == 5, "inner scope");
        const int m = n + 1;
        static_assert(m == 6, "const from const");
    }
    static_assert(n == 3, "outer scope restored");

    constexpr S s(4);
    static_assert(s.value == 4, "local constexpr object");
    constexpr int arr[] = {1, 2, 3};
    static_assert(arr[1] == 2, "local constexpr array");
    static_assert(T<n>::v == 3, "local constant as template argument");

    const int call_result = twice(3);
    static_assert(call_result == 6, "const from constexpr call");
    return n;
}

template<typename X> int in_template() {
    constexpr int n = 3;
    static_assert(n == 3, "local constant in template");
    static_assert(T<3>::v == 3, "template static member in template");
    return n;
}

int main() {
    std::printf("%d %d\n", check(), in_template<int>());
}
