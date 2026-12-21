#include <cstdio>
#include <initializer_list>
#include <utility>

int main() {
    std::pair<int, long> p{1, 2L};
    std::pair<const int, long> q = p;
    std::printf("q %d %ld\n", q.first, q.second);

    std::initializer_list<std::pair<const int, long>> il = {p};
    std::printf("il %d %ld\n", il.begin()->first, il.begin()->second);
}
