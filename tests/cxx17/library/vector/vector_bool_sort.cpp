#include <cstdio>
#include <vector>
#include <algorithm>
#include <iterator>
#include <type_traits>

static void show(const char* tag, std::vector<bool>& v) {
    std::printf("%s=", tag);
    for (bool b : v) std::printf("%d", (int)b);
    std::printf("\n");
}

int main() {
    std::vector<bool> a{true, false, true, false};
    using It = std::vector<bool>::iterator;
    static_assert(std::is_same<decltype(a.end() - a.begin()),
                               std::iterator_traits<It>::difference_type>::value, "diff type");
    std::sort(a.begin(), a.end());
    show("a", a);

    std::vector<bool> b{false, true, false};
    std::sort(b.begin(), b.end());
    show("b", b);

    std::vector<bool> c{true, true, false};
    std::sort(c.begin(), c.end());
    show("c", c);

    std::vector<bool> d{true, false, true, false, true, false, true, false,
                        true, false, true, false, true, false, true, false,
                        true, false};
    std::sort(d.begin(), d.end());
    show("d", d);
    return 0;
}
