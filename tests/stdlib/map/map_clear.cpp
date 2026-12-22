#include <cstdio>
#include <map>

int main() {
    std::map<int, int> m;
    for (int i = 0; i < 100; ++i) m[i] = i;
    std::printf("before size=%d empty=%d\n", (int)m.size(), (int)m.empty());
    m.clear();
    std::printf("after size=%d empty=%d\n", (int)m.size(), (int)m.empty());
    m.clear();
    std::printf("again size=%d empty=%d\n", (int)m.size(), (int)m.empty());
    m[3] = 30;
    m[1] = 10;
    std::printf("reinsert size=%d m1=%d m3=%d\n", (int)m.size(), m[1], m[3]);
    {
        std::map<int, int> inner;
        inner[5] = 50;
        inner.clear();
    }
    std::printf("done\n");
}
