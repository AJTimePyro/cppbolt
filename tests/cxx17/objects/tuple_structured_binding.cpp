#include <cstdio>
#include <string>
#include <tuple>
#include <utility>

std::tuple<int, int> make() { return std::tuple<int, int>(9, 10); }

int main() {
    auto [x, y] = std::tuple<int, int>{1, 2};
    std::printf("%d %d\n", x, y);

    auto t = std::tuple<int, std::string>{3, "hi"};
    auto [a, b] = t;
    std::printf("%d %s\n", a, b.c_str());

    auto [p, q] = std::tuple<std::tuple<int, int>, int>{std::tuple<int, int>(4, 5), 6};
    std::printf("%d %d %d\n", std::get<0>(p), std::get<1>(p), q);

    auto [m, n] = std::pair<int, int>{7, 8};
    std::printf("%d %d\n", m, n);

    auto [u, v] = make();
    std::printf("%d %d\n", u, v);

    std::tuple<int, int> source{11, 12};
    auto& [r, s] = source;
    r = 21;
    std::printf("%d %d %d\n", r, s, std::get<0>(source));
    return 0;
}
