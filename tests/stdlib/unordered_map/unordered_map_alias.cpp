#include <cstdio>
#include <unordered_map>

using M = std::unordered_map<int, int>;

int main() {
    M m;
    m[1] = 10;
    m[2] = 20;
    M::iterator it = m.find(2);
    std::printf("%d %d %d\n", (int)m.size(), it->second, m.at(1));
    return 0;
}
