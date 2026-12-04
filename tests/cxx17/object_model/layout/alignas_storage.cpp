#include <cstdio>
struct alignas(64) S { int v; };
alignas(64) unsigned char gbuf[128];
int main(){
    alignas(64) unsigned char buf[128];
    alignas(64) int a;
    S s;
    S arr[2];
    std::printf("%d %d %d %d %d\n",(int)((unsigned long)gbuf%64),(int)((unsigned long)buf%64),(int)((unsigned long)&a%64),(int)((unsigned long)&s%64),(int)((unsigned long)arr%64));
    return 0;
}
