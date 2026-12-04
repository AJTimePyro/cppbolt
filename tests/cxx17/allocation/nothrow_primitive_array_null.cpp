#include <cstdio>
#include <new>
void* operator new[](size_t, const std::nothrow_t&) noexcept { return 0; }
void operator delete[](void*, const std::nothrow_t&) noexcept {}
int main(){
    int g=0x5a5a5a5a;
    int* a=new(std::nothrow) int[4];
    double* b=new(std::nothrow) double[3];
    char* c=new(std::nothrow) char[8];
    std::printf("%d %d %d %d\n",a==0,b==0,c==0,g==0x5a5a5a5a);
    return 0;
}
