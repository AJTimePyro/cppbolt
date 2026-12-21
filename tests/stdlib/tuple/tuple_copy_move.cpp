#include <cstdio>
#include <tuple>

int main() {
    std::tuple<int, long> c(1, 2L);
    std::tuple<int, long> d(c);
    std::printf("copy=%d %ld\n", std::get<0>(d), std::get<1>(d));

    std::tuple<int, long> e(static_cast<std::tuple<int, long>&&>(c));
    std::printf("move=%d %ld\n", std::get<0>(e), std::get<1>(e));

    std::tuple<int> one(7);
    std::tuple<int> two(one);
    std::printf("one=%d\n", std::get<0>(two));

    std::tuple<int, int, int> three(1, 2, 3);
    std::tuple<int, int, int> four(three);
    std::printf("three=%d %d %d\n", std::get<0>(four), std::get<1>(four), std::get<2>(four));
}
