#include <cstdio>
#include <new>
struct alignas(64) T { int v; };
int main() {
    int one = 0, neg = 0;
    try { T* p = new T[0x7fffffff]; (void)p; }
    catch (const std::bad_alloc&) { one = 1; }
    catch (...) { one = 2; }
    int bad = -1;
    try { T* p = new T[bad]; (void)p; }
    catch (const std::bad_alloc&) { neg = 1; }
    catch (...) { neg = 2; }
    std::printf("one=%d neg=%d\n", one, neg);
    return 0;
}
