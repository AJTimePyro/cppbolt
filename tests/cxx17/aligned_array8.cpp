#include <cstdio>
struct alignas(8) S { double d; int v; };
int main() {
    S* p = new S[3];
    std::printf("p%%8=%d elem1%%8=%d\n", (int)(((unsigned long)p % 8) == 0),
                (int)(((unsigned long)&p[1] % 8) == 0));
    delete[] p;
    return 0;
}
