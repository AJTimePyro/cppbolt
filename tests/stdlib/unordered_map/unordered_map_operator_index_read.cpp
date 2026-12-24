#include <cstdio>
#include <unordered_map>

int main() {
    {
        std::unordered_map<int, int> warm;
        for (int i = 0; i < 32; ++i) warm[i * 7] = i * 3 + 1;
    }

    std::unordered_map<int, int> m;
    for (int i = 0; i < 64; ++i) m[i % 16]++;
    int bad = 0;
    for (int k = 0; k < 16; ++k) {
        if (m[k] != 4) ++bad;
    }
    std::printf("size=%d bad=%d\n", (int)m.size(), bad);

    std::unordered_map<int, int> big;
    for (int i = 0; i < 10000; ++i) big[i % 1000]++;
    int sum = 0;
    int bad_big = 0;
    for (int k = 0; k < 1000; ++k) {
        sum += big[k];
        if (big[k] != 10) ++bad_big;
    }
    std::printf("big size=%d sum=%d bad=%d\n", (int)big.size(), sum, bad_big);
}
