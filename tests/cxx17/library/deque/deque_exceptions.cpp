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

template <class T>
struct TagAlloc {
    typedef T value_type;
    int id;
    TagAlloc(int i = 0) : id(i) {}
    template <class U>
    TagAlloc(const TagAlloc<U>& o) : id(o.id) {}
    T* allocate(size_t n) { return std::allocator<T>().allocate(n); }
    void deallocate(T* p, size_t n) { std::allocator<T>().deallocate(p, n); }
    bool operator==(const TagAlloc& o) const { return id == o.id; }
    bool operator!=(const TagAlloc& o) const { return id != o.id; }
};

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
    {
        std::deque<Tracker, TagAlloc<Tracker> > src(6, Tracker(7), TagAlloc<Tracker>(1));
        Tracker::copies = 0;
        Tracker::throw_after = 2;
        bool caught = false;
        try {
            std::deque<Tracker, TagAlloc<Tracker> > dst(std::move(src), TagAlloc<Tracker>(2));
        } catch (int) {
            caught = true;
        }
        if (!caught) ++failures;
        if (Tracker::live != 6) { ++failures; std::printf("move_live=%d\n", Tracker::live); }
    }
    if (Tracker::live != 0) ++failures;
    std::printf("dq_exc=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
