#include <cstdio>
struct alignas(64) Aligned {
    int v;
    Aligned() : v(7) {}
};
int main() {
    Aligned* p = new Aligned();
    int aligned = ((unsigned long)p % 64) == 0;
    int value = p->v;
    delete p;
    Aligned* q = new Aligned[2];
    std::printf("v=%d a=%d\n", value, aligned);
    delete[] q;
    return 0;
}
