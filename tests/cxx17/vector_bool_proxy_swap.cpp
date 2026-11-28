#include <algorithm>
#include <cstdio>
#include <iterator>
#include <utility>
#include <vector>

static void print(const std::vector<bool>& v) {
    for (size_t i = 0; i < v.size(); ++i)
        std::printf("%d", v[i] ? 1 : 0);
    std::printf("\n");
}

int main() {
    std::vector<bool> v(20, false);
    v[7] = true;
    v[8] = true;
    swap(v[7], v[8]);
    print(v);
    std::iter_swap(v.begin() + 7, v.begin() + 8);
    print(v);
    std::swap_ranges(v.begin(), v.begin() + 9, v.begin() + 10);
    print(v);
}
