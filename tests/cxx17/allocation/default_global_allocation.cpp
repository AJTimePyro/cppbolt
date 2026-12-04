#include <cstdio>
#include <new>
int main() {
    int* p = new int(7);
    int value = *p;
    delete p;
    void* q = ::operator new(8);
    ::operator delete(q);
    std::printf("v=%d ok=%d\n", value, q != 0);
}
