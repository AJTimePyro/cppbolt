#include <cstdio>
#include <utility>

struct Tracker {
    int value;
    explicit Tracker(int v) : value(v) {}
    Tracker& operator=(int v) { value = v; return *this; }
};

int main() {
    int a = 1;
    int old = std::exchange(a, 2);
    std::printf("%d %d\n", a, old);

    // U defaults to T, and an explicit different U is assigned through.
    int b = 10;
    long old_b = std::exchange(b, 11L);
    std::printf("%d %ld\n", b, old_b);

    Tracker t(5);
    Tracker prev = std::exchange(t, Tracker(6));
    std::printf("%d %d\n", t.value, prev.value);
    return 0;
}
