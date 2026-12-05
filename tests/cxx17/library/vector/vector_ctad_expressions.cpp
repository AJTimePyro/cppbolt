#include <cstdio>
#include <memory>
#include <type_traits>
#include <vector>

int main() {
    int values[] = {1, 2, 3};
    std::vector a{1, 2, 3};
    std::vector b(3, 7);
    std::vector c(values, values + 3);
    auto d = std::vector{1, 2, 3};
    auto e = std::vector(values, values + 3);
    auto f = std::vector(values, values + 3, std::allocator<int>{});
    auto p = new std::vector{1, 2, 3};

    std::printf("identity=%d%d%d%d%d%d%d\n",
                (int)std::is_same<decltype(a), std::vector<int> >::value,
                (int)std::is_same<decltype(b), std::vector<int> >::value,
                (int)std::is_same<decltype(c), std::vector<int> >::value,
                (int)std::is_same<decltype(d), std::vector<int> >::value,
                (int)std::is_same<decltype(e), std::vector<int> >::value,
                (int)std::is_same<decltype(f), std::vector<int> >::value,
                (int)std::is_same<decltype(p), std::vector<int>*>::value);
    std::printf("values=%d%d%d%d%d%d\n", b[0], c[2], (int)a.size(), (int)d.size(),
                (int)e.size(), (int)p->size());
    delete p;
}
