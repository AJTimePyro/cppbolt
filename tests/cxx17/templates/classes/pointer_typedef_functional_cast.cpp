#include <cstdio>

template <class Alloc>
struct Buf {
    typedef typename Alloc::pointer pointer;
    pointer p;
    Buf() : p(pointer()) {}
    explicit Buf(pointer q) : p(pointer(q)) {}
};

template <class T>
struct RawAlloc {
    typedef T* pointer;
};

int main() {
    int x = 42;
    int* px = &x;
    Buf<RawAlloc<int*> > b1;
    Buf<RawAlloc<int*> > b2(&px);
    std::printf("%d %d\n", b1.p == nullptr ? 1 : 0, **b2.p);
    return (b1.p == nullptr && **b2.p == 42) ? 0 : 1;
}
