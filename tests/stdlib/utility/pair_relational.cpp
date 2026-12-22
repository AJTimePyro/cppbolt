#include <algorithm>
#include <cstdio>
#include <functional>
#include <queue>
#include <utility>
#include <vector>

typedef std::pair<int, int> P;

int main() {
    P ps[8] = {{0, 0}, {0, 1}, {1, 0}, {1, 1}, {-1, 2}, {2, -1}, {-2147483647 - 1, 2147483647}, {2147483647, -2147483647 - 1}};

    int mismatches = 0;
    for (int i = 0; i < 8; ++i) {
        for (int j = 0; j < 8; ++j) {
            bool eq = ps[i] == ps[j];
            bool ne = ps[i] != ps[j];
            bool lt = ps[i] < ps[j];
            bool le = ps[i] <= ps[j];
            bool gt = ps[i] > ps[j];
            bool ge = ps[i] >= ps[j];
            std::printf("%d%d%d%d%d%d ", eq, ne, lt, le, gt, ge);
            if (ne != !eq || le != !gt || ge != !lt || gt != (ps[j] < ps[i]) || le != !(ps[j] < ps[i]))
                ++mismatches;
            if (std::greater<P>()(ps[i], ps[j]) != (ps[j] < ps[i]))
                ++mismatches;
            if (std::greater<>()(ps[i], ps[j]) != (ps[j] < ps[i]))
                ++mismatches;
        }
        std::printf("\n");
    }
    std::printf("mismatches=%d\n", mismatches);

    std::vector<P> v;
    v.push_back(P(100, 2));
    v.push_back(P(19, 1));
    v.push_back(P(27, 2));
    v.push_back(P(25, 1));
    v.push_back(P(15, 1));
    std::sort(v.begin(), v.end(), std::greater<P>());
    for (unsigned i = 0; i < v.size(); ++i) std::printf("%d,%d ", v[i].first, v[i].second);
    std::printf("\n");

    std::priority_queue<P, std::vector<P>, std::greater<P> > pq;
    pq.push(P(5, 0));
    pq.push(P(1, 0));
    pq.push(P(3, 0));
    while (!pq.empty()) {
        std::printf("%d ", pq.top().first);
        pq.pop();
    }
    std::printf("\n");
}
