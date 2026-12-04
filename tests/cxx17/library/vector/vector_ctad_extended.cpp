#include <cstdio>
#include <memory>
#include <type_traits>
#include <vector>

int main() {
    std::vector a{1, 2, 3};
    std::vector b(5, 42);
    int values[] = {1, 2, 3};
    std::vector c(values, values + 3);
    std::vector d(values, values + 3, std::allocator<int>{});
    std::vector e(a);
    std::vector f(static_cast<std::vector<int>&&>(a));
    std::vector g{true, false};
    std::vector h = {1.5, 2.5};
    std::printf("sizes=%d%d%d%d%d%d%d%d\n", (int)a.size(), (int)b.size(), (int)c.size(),
                (int)d.size(), (int)e.size(), (int)f.size(), (int)g.size(), (int)h.size());
    std::printf("types=%d%d%d%d%d%d%d%d\n",
                static_cast<int>(std::is_same<decltype(a), std::vector<int> >::value),
                static_cast<int>(std::is_same<decltype(b), std::vector<int> >::value),
                static_cast<int>(std::is_same<decltype(c), std::vector<int> >::value),
                static_cast<int>(std::is_same<decltype(d), std::vector<int> >::value),
                static_cast<int>(std::is_same<decltype(e), std::vector<int> >::value),
                static_cast<int>(std::is_same<decltype(f), std::vector<int> >::value),
                static_cast<int>(std::is_same<decltype(g), std::vector<bool> >::value),
                static_cast<int>(std::is_same<decltype(h), std::vector<double> >::value));
    std::printf("elements=%d%d%d%d\n", b[0], c[2], d[2], h[1] > 2 ? 1 : 0);
}
