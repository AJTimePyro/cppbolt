#include <cstdio>
#include <utility>

struct Vec {
    int x = 0;
    int& emplace_back(int v) { x = v; return x; }
};
struct VoidVec {
    int x = 0;
    void emplace_back(int v) { x = v; }
};

template <class C>
struct QueueLike {
    C c;
    template <class... Args>
    decltype(auto) emplace(Args&&... args) {
        return c.emplace_back(std::forward<Args>(args)...);
    }
};

int main() {
    QueueLike<Vec> q1;
    decltype(auto) r = q1.emplace(42);
    r = 99;
    QueueLike<VoidVec> q2;
    q2.emplace(7);
    std::printf("%d %d\n", q1.c.x, q2.c.x);
    return (q1.c.x == 99 && q2.c.x == 7) ? 0 : 1;
}
