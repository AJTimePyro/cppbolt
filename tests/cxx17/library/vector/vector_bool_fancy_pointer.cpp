#include <cstdio>
#include <iterator>
#include <memory>
#include <type_traits>
#include <utility>
#include <vector>
#include "fancy_allocator.h"

int main() {
    using A = FancyAlloc<bool>;
    std::vector<bool, A> v(A(1));
    v.push_back(true);
    v.push_back(false);
    v.reserve(16);
    v.erase(v.begin());
    std::vector<bool, A> w(v);
    w.push_back(true);
    swap(v, w);
    std::printf("size=%d first=%d last=%d\n", (int)v.size(), v[0] ? 1 : 0, v[v.size() - 1] ? 1 : 0);
    std::printf("max=%d\n", v.max_size() > 0 ? 1 : 0);
}
