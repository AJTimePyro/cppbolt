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
struct Placement {
    int value = 11;
    static void* operator new[](size_t n, double scale, int extra) {
        return scale == 3.5 && extra == 4 ? malloc(n) : nullptr;
    }
    static void operator delete[](void* p) noexcept { free(p); }
};
static bool placement_unwind();
int main(){
    Placement* p = new (3.5, 4) Placement[3];
    if (!p || p[2].value != 11) return 1;
    delete[] p;
    Ordinary* o=new Ordinary[2];
    int v = o[1].v;
    delete[] o;
    std::printf("ordinary nc=%d v=%d dc=%d\n",nc,v,dc);
    Aligned* b=new Aligned[2];
    std::printf("aligned anc=%d align=%d v=%d\n",anc,((unsigned long)b%64)==0,b[1].v);
    delete[] b;
    std::printf("aligned adc=%d\n",adc);
    return placement_unwind() ? 0 : 1;
}

static int placement_evaluations;
static int placement_events;
static void* placement_base;
static int placement_tag() { return ++placement_evaluations + 6; }

struct alignas(32) ThrowingPlacement {
    ThrowingPlacement() {
        if (placement_events == 1) throw 42;
        placement_events = 1;
    }
    ~ThrowingPlacement() { placement_events = 2; }

    static void* operator new[](size_t n, std::align_val_t align, double ratio, int tag) {
        if (ratio != 1.25 || tag != 7) throw 43;
        placement_base = ::operator new[](n, align);
        return placement_base;
    }
    static void operator delete[](void* p, std::align_val_t align, double ratio, int tag) noexcept {
        if (p == placement_base && (size_t)align == 32 && ratio == 1.25 && tag == 7 && placement_events == 2)
            placement_events = 3;
        ::operator delete[](p, align);
    }
};

static bool placement_unwind() {
    try {
        new (1.25, placement_tag()) ThrowingPlacement[2];
    } catch (int code) {
        return code == 42 && placement_evaluations == 1 && placement_events == 3;
    }
    return false;
}
