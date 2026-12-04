#include <cstdio>
#include <new>
#include <exception>

static int deallocs = 0;
struct Fragile {
    int v;
    Fragile(int x) : v(x) {}
    static void* operator new(unsigned long n) { return ::operator new(n); }
    static void operator delete(void* p) { ++deallocs; ::operator delete(p); }
};

int main() {
    int* p = new int(5);
    int* a = new int[3];
    std::printf("basic=%d %d\n", *p == 5, a != 0);
    delete p;
    delete[] a;

    int caught = 0;
    try { throw std::bad_alloc(); }
    catch (const std::bad_alloc&) { caught = 1; }
    catch (const std::exception&) { caught = 2; }
    std::printf("helper=%d\n", caught);

    try { Fragile* f = new Fragile(9); delete f; }
    catch (...) { std::printf("unexpected\n"); }
    std::printf("dealloc=%d\n", deallocs);
    return 0;
}
