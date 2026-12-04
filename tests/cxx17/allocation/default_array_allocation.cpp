#include <cstdio>
#include <new>
int main() {
    int* a = new int[3];
    a[0] = 5;
    int value = a[0];
    delete[] a;
    void* p = ::operator new[](8);
    ::operator delete[](p);
    std::printf("a=%d ok=%d\n", value, p != 0);
}
