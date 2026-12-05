#include <cstdio>
#include <iterator>
#include <vector>

static int increments = 0;
struct InputIt {
    typedef std::input_iterator_tag iterator_category;
    typedef int value_type;
    typedef int difference_type;
    typedef const int* pointer;
    typedef const int& reference;
    const int* p;
    InputIt(const int* q = 0) : p(q) {}
    const int& operator*() const { return *p; }
    InputIt& operator++() { ++increments; ++p; return *this; }
    InputIt operator++(int) { InputIt t = *this; ++increments; ++p; return t; }
    bool operator==(const InputIt& o) const { return p == o.p; }
    bool operator!=(const InputIt& o) const { return p != o.p; }
};

int main() {
    int a[5] = {1, 2, 3, 4, 5};
    increments = 0;
    std::vector<int> v(InputIt(a), InputIt(a + 5));
    bool once = increments <= 6 && v.size() == 5 && v[4] == 5;
    increments = 0;
    std::vector<int> w;
    w.assign(InputIt(a), InputIt(a + 5));
    bool assign_once = increments <= 6 && w.size() == 5 && w[0] == 1;
    std::printf("range=%d%d\n", once, assign_once);
    return 0;
}
