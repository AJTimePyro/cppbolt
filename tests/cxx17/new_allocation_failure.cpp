#include <cstdio>
#include <new>
int main() {
    int caught = 0;
    try { void* p = operator new((size_t)-1); (void)p; }
    catch (const std::bad_alloc&) { caught = 1; }
    std::printf("caught=%d\n", caught);
}
