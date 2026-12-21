#include <cstdio>
#include <stdexcept>
#include <unordered_map>

int main() {
    std::unordered_map<int, int> m;
    m[1] = 1;
    bool threw = false;
    try {
        m.at(99);
    } catch (std::out_of_range&) {
        threw = true;
    }
    std::printf("throws=%d\n", threw);
    return 0;
}
