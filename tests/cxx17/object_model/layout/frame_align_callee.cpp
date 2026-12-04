#include <cstdio>
struct alignas(64) S { unsigned char x[64]; };
unsigned long callee(int v) {
    alignas(64) unsigned char buf[64];
    S s;
    buf[0]=(unsigned char)v;
    s.x[0]=(unsigned char)v;
    return ((unsigned long)buf%64) | ((unsigned long)&s%64);
}
int main(){
    volatile int pad=1;
    std::printf("%lu\n",callee(pad));
    return 0;
}
