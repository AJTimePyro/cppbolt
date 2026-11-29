#include <cstdio>
#include <vector>
#include <algorithm>

static long comps = 0;
struct CountingLess {
    bool operator()(int a, int b) const { ++comps; return a < b; }
};

static bool check(int n, int pattern, unsigned seed) {
    std::vector<int> v(n);
    for (int i = 0; i < n; ++i) {
        switch (pattern) {
            case 0: v[i] = i; break;
            case 1: v[i] = n - i; break;
            case 2: v[i] = 0; break;
            case 3: v[i] = (i * 7) % 5; break;
            default: seed = seed * 1103515245u + 12345u; v[i] = (int)(seed % 1009u); break;
        }
    }
    comps = 0;
    std::sort(v.begin(), v.end(), CountingLess{});
    for (int i = 1; i < n; ++i) if (v[i - 1] > v[i]) return false;
    int bits = 0;
    for (int m = n; m > 0; m >>= 1) ++bits;
    long bound = 16L * n * (bits + 1);
    return comps <= bound;
}

int main() {
    bool ok = true;
    int sizes[] = {8, 16, 32, 64, 128, 256};
    for (int i = 0; i < 6; ++i)
        for (int p = 0; p < 5; ++p)
            if (!check(sizes[i], p, 7u)) ok = false;
    std::printf("sort_complexity=%d\n", ok ? 1 : 0);
    return 0;
}
