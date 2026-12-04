#include <cstdio>
#include <cstdlib>
#include <new>
static int calls=0, aligns=0;
static void* aligned_malloc(size_t n,size_t a){void* r=malloc(n+a+8);unsigned long b=(unsigned long)r+8;unsigned long p=b-(b%a);*(void**)(p-4)=r;return (void*)p;}
void* operator new[](size_t n, std::align_val_t a){++calls;aligns=(size_t)a;return aligned_malloc(n?n:1,(size_t)a);}
void* operator new[](size_t n, std::align_val_t a, const std::nothrow_t&){++calls;aligns=(size_t)a;return aligned_malloc(n?n:1,(size_t)a);}
void operator delete[](void* p, std::align_val_t) noexcept {if(p)free(*(void**)((unsigned long)p-4));}
void operator delete[](void* p, std::align_val_t, const std::nothrow_t&) noexcept {if(p)free(*(void**)((unsigned long)p-4));}
struct alignas(64) O{int v;O():v(7){}~O(){}};
int main(){O* p=new (std::nothrow) O[3];std::printf("calls=%d align=%d v=%d\n",calls,(int)aligns,p?p[2].v:-1);delete[] p;return 0;}
