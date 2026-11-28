#include <cstdio>
#include <functional>
#include <vector>

int main() {
    std::vector<bool> a{true, false, true};
    std::vector<bool> b{true, false, true};
    std::hash<std::vector<bool> > h;
    std::printf("hash=%d\n", (int)(h(a) == h(b)));
}
