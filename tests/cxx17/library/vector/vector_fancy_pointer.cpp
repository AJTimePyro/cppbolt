#include <cstdio>
#include <iterator>
#include <memory>
#include <type_traits>
#include <utility>
#include <vector>
#include "fancy_allocator.h"

int main() {
    using A = FancyAlloc<int>;
    std::vector<int, A> v(A(1));
    v.push_back(1);
    v.push_back(2);
    v.insert(v.begin(), 0);
    v.reserve(16);
    v.erase(v.begin());
    std::printf("size=%d first=%d last=%d\n", (int)v.size(), v[0], v[v.size() - 1]);
    int* raw = v.data();
    std::printf("data=%d sum=%d\n", raw == &v[0] ? 1 : 0, raw[0] + raw[1]);
}
