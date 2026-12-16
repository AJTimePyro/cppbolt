#include <cstdio>
#include <unordered_map>
#include <utility>

int main() {
    std::unordered_map m{std::pair<int, long>{1, 2L}, std::pair<int, long>{3, 4L}};
    std::printf("size %zu\n", m.size());
    std::printf("m1 %ld m3 %ld\n", m.at(1), m.at(3));
}
