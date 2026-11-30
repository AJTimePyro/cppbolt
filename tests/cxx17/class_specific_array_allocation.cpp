#include <cstdio>
#include <cstdlib>
#include <new>
static int nc=0, dc=0, sdc=0, anc=0, adc=0, asz=0;
struct Ordinary {
    int v;
    Ordinary():v(9){}
    static void* operator new[](size_t n){ ++nc; return malloc(n?n:1); }
    static void operator delete[](void* p) noexcept { ++dc; free(p); }
};
struct alignas(64) Aligned {
    int v;
    Aligned():v(7){}
    static void* operator new[](size_t n, std::align_val_t a){
        ++anc;
        void* r=malloc(n+(size_t)a+8);
        unsigned long b=(unsigned long)r+8;
        unsigned long q=b-(b%(size_t)a);
        *(void**)(q-4)=r;
        return (void*)q;
    }
    static void operator delete[](void* p, std::align_val_t) noexcept { ++adc; (void)p; }
};
int main(){
    Ordinary* o=new Ordinary[2];
    int v = o[1].v;
    delete[] o;
    std::printf("ordinary nc=%d v=%d dc=%d\n",nc,v,dc);
    Aligned* b=new Aligned[2];
    std::printf("aligned anc=%d align=%d v=%d\n",anc,((unsigned long)b%64)==0,b[1].v);
    delete[] b;
    std::printf("aligned adc=%d\n",adc);
    return 0;
}
