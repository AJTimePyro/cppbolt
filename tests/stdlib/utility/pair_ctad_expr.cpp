#include <cstdio>
#include <queue>
#include <utility>
#include <vector>

std::pair<int, int> make_pair_value() {
    return std::pair{5, 6};
}

void take(std::pair<int, int> p) {
    std::printf("take=%d,%d", p.first, p.second);
}

int main() {
    std::queue<std::pair<int, int> > pq;
    pq.push(std::pair{5, 1});
    std::printf("queue=%d,%d\n", pq.front().first, pq.front().second);

    std::pair<int, int> p = std::pair{2, 3};
    std::printf("assign=%d,%d\n", p.first, p.second);

    std::printf("ret=%d,%d\n", make_pair_value().first, make_pair_value().second);

    take(std::pair{7, 8});
    std::printf("\n");

    std::vector<int> v = std::vector{1, 2, 3};
    std::printf("vector=%d,%d,%d\n", v[0], v[1], v[2]);
}
