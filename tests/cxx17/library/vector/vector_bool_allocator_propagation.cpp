#include <cstdio>
#include <utility>
#include <vector>

int main() {
    std::vector<bool> a;
    a.push_back(true);
    a.push_back(false);
    std::vector<bool> b(a);
    b = a;
    std::vector<bool> c;
    c = static_cast<std::vector<bool>&&>(b);
    swap(a, c);
    std::printf("copy=%d%d move=%d%d swap=%d%d\n", (int)b.size(), b.empty() || !b[0] ? 0 : 1,
                (int)c.size(), c.empty() || !c[0] ? 0 : 1, (int)a.size(),
                a.empty() || !a[0] ? 0 : 1);
}
