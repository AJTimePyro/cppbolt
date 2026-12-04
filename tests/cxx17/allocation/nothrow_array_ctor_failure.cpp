#include <cstdio>
#include <new>
static int ctors, dtors, throw_at;
static int order[16];
struct alignas(64) O {
    int v;
    O():v(ctors++) { if (ctors-1==throw_at) throw 42; order[ctors-1]=ctors-1; }
    ~O(){ order[8+dtors]=-(ctors-1-dtors); ++dtors; }
};
static void test(int at) {
    ctors=0; dtors=0; throw_at=at;
    int caught=0;
    try { O* p = new (std::nothrow) O[4]; (void)p; }
    catch (int x) { caught=x; }
    int ok=1;
    for (int i=0;i<ctors;i++) if (order[i]!=i) ok=0;
    for (int i=0;i<dtors;i++) if (order[8+i]!=-(ctors-1-i)) ok=0;
    std::printf("at=%d caught=%d ctors=%d dtors=%d ok=%d\n", at, caught, ctors, dtors, ok);
}
int main() {
    test(0); test(1); test(3); test(-1);
    return 0;
}
