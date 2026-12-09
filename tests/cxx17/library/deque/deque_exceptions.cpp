#include <cstdio>
#include <deque>
struct Tracker {
    static int live;
    static int copies;
    static int throw_after;
    int v;
    Tracker(int x = 0) : v(x) { ++live; }
    Tracker(const Tracker& o) : v(o.v) {
        if (copies++ == throw_after) throw 42;
        ++live;
    }
    Tracker& operator=(const Tracker& o) { v = o.v; return *this; }
    ~Tracker() { --live; }
};
int Tracker::live = 0;
int Tracker::copies = 0;
int Tracker::throw_after = -1;
int main() {
    int failures = 0;
    {
        Tracker src[10];
        Tracker::copies = 0;
        Tracker::throw_after = 3;
        bool caught = false;
        try {
            std::deque<Tracker> d(src, src + 10);
        } catch (int) {
            caught = true;
        }
        if (!caught) ++failures;
        if (Tracker::live != 10) { ++failures; std::printf("live=%d\n", Tracker::live); }
    }
    if (Tracker::live != 0) ++failures;
    std::printf("dq_exc=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
