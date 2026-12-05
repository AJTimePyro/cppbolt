#include <cstdio>
#include <vector>
int main() {
    std::vector<bool> v{false, true, false};
    bool bits[] = {true, false, true};
    auto it = v.insert(v.cbegin() + 1, bits, bits + 3);
    const std::vector<bool>& cv = v;
    bool distances = v.end() - cv.begin() == 6 && cv.end() - v.begin() == 6
                  && v.rend() - cv.rbegin() == 6 && cv.rend() - v.rbegin() == 6;
    bool reverse = v.rbegin() == cv.rbegin() && cv.rbegin() < v.rend();
    std::printf("%d %d %d %d%d%d%d%d%d\n", it == v.begin() + 1, distances, reverse,
                v[0] ? 1 : 0, v[1] ? 1 : 0, v[2] ? 1 : 0,
                v[3] ? 1 : 0, v[4] ? 1 : 0, v[5] ? 1 : 0);
}
