#include <cstdio>
#include <vector>

// A single-pass iterator whose increment mutates a shared cursor. Calling
// std::distance before copying would consume the range.
struct InputIt {
    typedef std::input_iterator_tag iterator_category;
    typedef int difference_type;
    typedef int value_type;
    typedef int* pointer;
    typedef int& reference;

    int* data;
    int* pos;
    InputIt(int* d, int* p) : data(d), pos(p) {}
    int& operator*() const { return data[*pos]; }
    InputIt& operator++() { ++*pos; return *this; }
    bool operator!=(const InputIt& o) const { return *pos != *o.pos; }
    bool operator==(const InputIt& o) const { return *pos == *o.pos; }
};

int main() {
    int arr[4] = {1, 2, 3, 99};
    int cursor = 0;
    int finish = 3;

    InputIt first(arr, &cursor), last(arr, &finish);
    std::vector<int> v(first, last);
    printf("ctor=%d %d %d %d\n", (int)v.size(), v[0], v[1], v[2]);

    cursor = 0;
    InputIt first2(arr, &cursor), last2(arr, &finish);
    v.assign(first2, last2);
    printf("assign=%d %d %d %d\n", (int)v.size(), v[0], v[1], v[2]);

    cursor = 0;
    InputIt first3(arr, &cursor), last3(arr, &finish);
    v.insert(v.begin() + 1, first3, last3);
    printf("insert=%d %d %d %d %d\n", (int)v.size(), v[0], v[1], v[2], v[3]);
    return 0;
}
