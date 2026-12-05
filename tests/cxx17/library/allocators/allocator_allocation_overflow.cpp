#include <cstdio>
#include <new>
#include <memory>
int main() {
    std::allocator<int> a;
    int caught = 0;
    try { a.allocate(a.max_size() + 1); }
    catch (const std::bad_alloc&) { caught = 1; }
    std::printf("%d\n", caught);
}
