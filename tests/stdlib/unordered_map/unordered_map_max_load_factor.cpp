#include <cstdio>
#include <unordered_map>

int main() {
    std::unordered_map<int, int> m;
    m.max_load_factor(0.5f);
    for (int i = 0; i < 10; ++i)
        m[i] = i;
    std::printf("size=%d under=%d\n", (int)m.size(), (int)(m.load_factor() <= 0.5f));
    m.max_load_factor(2.0f);
    std::printf("stored=%d\n", (int)(m.max_load_factor() == 2.0f));
    std::printf("found=%d\n", (int)(m.find(7) != m.end()));
}
