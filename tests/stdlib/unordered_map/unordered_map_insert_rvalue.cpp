#include <cstdio>
#include <unordered_map>
#include <utility>

struct MoveTracked {
    int v;
    MoveTracked(int x) : v(x) {}
    MoveTracked(MoveTracked&& o) : v(o.v) { o.v = -1; }
    MoveTracked& operator=(MoveTracked&& o) {
        v = o.v;
        o.v = -1;
        return *this;
    }

private:
    MoveTracked(const MoveTracked&);
    MoveTracked& operator=(const MoveTracked&);
};

int main() {
    std::unordered_map<int, MoveTracked> m;
    MoveTracked b(3);
    m.insert(std::make_pair(4, static_cast<MoveTracked&&>(b)));
    std::printf("b=%d m4=%d size=%d\n", b.v, m.find(4)->second.v, (int)m.size());

    MoveTracked c(5);
    m.insert(m.begin(), std::make_pair(6, static_cast<MoveTracked&&>(c)));
    std::printf("c=%d m6=%d size=%d\n", c.v, m.find(6)->second.v, (int)m.size());
    return 0;
}
