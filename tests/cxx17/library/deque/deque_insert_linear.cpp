#include <cstdio>
#include <deque>
#include <iterator>
#include <vector>

struct MoveCounter {
    static long moves;
    int v;
    MoveCounter(int x = 0) : v(x) {}
    MoveCounter(const MoveCounter& o) : v(o.v) { ++moves; }
    MoveCounter(MoveCounter&& o) : v(o.v) { ++moves; }
    MoveCounter& operator=(const MoveCounter& o) {
        v = o.v;
        ++moves;
        return *this;
    }
    MoveCounter& operator=(MoveCounter&& o) {
        v = o.v;
        ++moves;
        return *this;
    }
};
long MoveCounter::moves = 0;

// A single-pass iterator over an int array.
struct InputIt {
    typedef std::input_iterator_tag iterator_category;
    typedef int value_type;
    typedef std::ptrdiff_t difference_type;
    typedef const int* pointer;
    typedef const int& reference;
    const int* p;
    explicit InputIt(const int* q = nullptr) : p(q) {}
    reference operator*() const { return *p; }
    pointer operator->() const { return p; }
    InputIt& operator++() {
        ++p;
        return *this;
    }
    InputIt operator++(int) {
        InputIt t = *this;
        ++p;
        return t;
    }
    bool operator==(const InputIt& o) const { return p == o.p; }
    bool operator!=(const InputIt& o) const { return p != o.p; }
};

int main() {
    int failures = 0;

    // Fill insertion in the middle stays linear.
    std::deque<MoveCounter> d;
    for (int i = 0; i < 1000; ++i) d.push_back(MoveCounter(i));
    MoveCounter::moves = 0;
    d.insert(d.begin() + 500, 500, MoveCounter(-1));
    if (MoveCounter::moves > 2500) {
        ++failures;
        std::printf("moves=%ld\n", MoveCounter::moves);
    }
    if (d.size() != 1500) ++failures;
    if (d[499].v != 499 || d[500].v != -1 || d[999].v != -1 || d[1000].v != 500) ++failures;

    // Fill insertion at the front shifts backward.
    MoveCounter::moves = 0;
    d.insert(d.begin() + 10, 400, MoveCounter(-2));
    if (MoveCounter::moves > 2500) {
        ++failures;
        std::printf("front moves=%ld\n", MoveCounter::moves);
    }
    if (d.size() != 1900 || d[10].v != -2 || d[409].v != -2 || d[410].v != 10) ++failures;

    // Aliasing: the inserted value refers to an element of the same deque.
    std::deque<int> a;
    for (int i = 0; i < 8; ++i) a.push_back(i);
    a.insert(a.begin() + 1, 5, a[2]);
    if (a.size() != 13) ++failures;
    for (int i = 1; i < 6; ++i)
        if (a[i] != 2) ++failures;
    if (a[6] != 1 || a[7] != 2) ++failures;

    // Single-pass input iterator insertion.
    int raw[] = {10, 20, 30};
    std::deque<int> in = {1, 2};
    in.insert(in.begin() + 1, InputIt(raw), InputIt(raw + 3));
    if (in.size() != 5 || in[0] != 1 || in[1] != 10 || in[3] != 30 || in[4] != 2) ++failures;


    std::printf("deque_insert_linear=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
