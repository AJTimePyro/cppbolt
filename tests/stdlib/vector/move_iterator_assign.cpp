#include <vector>
#include <iterator>
#include <cstdio>
struct TrackMove {
    int v;
    explicit TrackMove(int x) : v(x) {}
    TrackMove(const TrackMove&) = delete;
    TrackMove& operator=(const TrackMove&) = delete;
    TrackMove(TrackMove&& o) noexcept : v(o.v) { o.v = -1; }
    TrackMove& operator=(TrackMove&& o) noexcept {
        v = o.v;
        o.v = -1;
        return *this;
    }
};
template <class It>
void put(TrackMove* dst, It src) { dst[0] = *src; }
int main() {
    std::vector<TrackMove> src;
    src.emplace_back(77);
    src.emplace_back(88);
    src.emplace_back(99);
    TrackMove dst(0);
    dst = *std::make_move_iterator(src.begin());
    printf("assign: %d %d\n", dst.v, src[0].v);
    TrackMove direct(*std::make_move_iterator(src.begin() + 1));
    printf("direct: %d %d\n", direct.v, src[1].v);
    TrackMove arr[1] = {TrackMove(0)};
    put(arr, std::make_move_iterator(src.begin() + 2));
    printf("tmpl: %d %d\n", arr[0].v, src[2].v);

    std::vector<TrackMove> s2;
    s2.emplace_back(20);
    s2.emplace_back(30);
    s2.emplace_back(50);
    std::vector<TrackMove> d2;
    d2.emplace_back(1);
    d2.emplace_back(2);
    d2.reserve(8);
    d2.insert(d2.begin() + 1, std::make_move_iterator(s2.begin() + 2),
              std::make_move_iterator(s2.end()));
    printf("insert: %d %d %d src=%d\n", d2[0].v, d2[1].v, d2[2].v, s2[2].v);
    d2.assign(std::make_move_iterator(s2.begin()), std::make_move_iterator(s2.begin() + 2));
    printf("vassign: %d %d src=%d %d\n", d2[0].v, d2[1].v, s2[0].v, s2[1].v);
    return 0;
}
