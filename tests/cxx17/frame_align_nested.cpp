#include <cstdio>
struct alignas(64) A64 { int v; A64(int x):v(x){} ~A64(){} };
struct alignas(32) A32 { int v; A32(int x):v(x){} ~A32(){} };
struct alignas(128) A128 { char x[128]; };
static unsigned long modp(void* p, unsigned long a){ return (unsigned long)p % a; }
static unsigned long deep(int n, volatile int* p) {
    alignas(64) char b64[64];
    alignas(32) int a32[4];
    A64 o(n);
    b64[0]=(char)n; a32[0]=n; *p += o.v;
    if (n==0) throw 7;
    unsigned long r = modp(b64,64)|modp(a32,32)|modp(&o,64);
    if (n>1) r |= deep(n-1,p);
    return r;
}
static unsigned long mid(int n, volatile int* p) {
    alignas(32) char b32[32];
    A32 o(n);
    b32[0]=(char)n; *p += o.v;
    try { return modp(b32,32)|modp(&o,32)|deep(n,p); }
    catch(int e) { *p += e; return modp(b32,32)|modp(&o,32); }
}
static int hi128() {
    alignas(128) char buf[128];
    A128 a;
    buf[0]=1; a.x[0]=2;
    return (int)(modp(buf,128)|modp(&a,128));
}
int main() {
    volatile int acc=0;
    unsigned long r1 = mid(3,&acc);
    unsigned long r2 = mid(0,&acc);
    std::printf("%lu %lu %d %d\n", r1, r2, (int)acc, hi128());
    return 0;
}
