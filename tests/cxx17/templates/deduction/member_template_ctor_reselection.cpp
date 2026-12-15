#include <cstdio>
#include <tuple>

// The empty pack must not reuse the tuple<int> constructor specialization
// instantiated by the first call.
struct S {
    int n;
    template <class... A>
    S(std::tuple<A...>) : n((int)sizeof...(A)) {}
};

int main() {
    S a(std::tuple<int>{});
    S b(std::tuple<>{});
    std::printf("%d %d\n", a.n, b.n);
    return 0;
}
