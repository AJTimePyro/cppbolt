#include <cstdio>
#include <vector>
#include <algorithm>
#include <iterator>

int main() {
    std::vector<int> v{1, 2, 3, 4, 5, 6, 7, 8};
    auto r = v.rbegin();
    std::printf("rev=%d%d%d%d diff=%d\n",
                *r, *(r + 1), *(r + 3), r[2], (int)(v.rend() - v.rbegin()));
    std::sort(v.begin(), v.end());
    std::printf("asc=");
    for (int x : v) std::printf("%d", x);
    std::printf("\n");
    std::sort(v.rbegin(), v.rend());
    std::printf("desc=");
    for (int x : v) std::printf("%d", x);
    std::printf("\n");
    return 0;
}
