#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>
#include <stdexcept>

static int allocs = 0, deallocs = 0;
static bool fail_alloc = false;
static int throw_copy_at = -1, copies = 0;

struct CopyT {
    using propagate_on_container_copy_assignment = std::true_type;
    using propagate_on_container_move_assignment = std::false_type;
    using propagate_on_container_swap = std::false_type;
};
struct MoveFalseT {
    using propagate_on_container_copy_assignment = std::false_type;
    using propagate_on_container_move_assignment = std::false_type;
    using propagate_on_container_swap = std::false_type;
};
struct SwapT {
    using propagate_on_container_copy_assignment = std::false_type;
    using propagate_on_container_move_assignment = std::false_type;
    using propagate_on_container_swap = std::true_type;
};

template <class T, class Tr>
struct A : Tr {
    using value_type = T;
    using is_always_equal = std::false_type;
    int id;
    explicit A(int i=0):id(i){}
    A(const A& o):id(o.id){}
    template<class U> A(const A<U,Tr>& o):id(o.id){}
    template<class U> struct rebind { using other = A<U,Tr>; };
    T* allocate(size_t n) {
        if (fail_alloc) throw std::bad_alloc();
        ++allocs;
        return static_cast<T*>(::operator new(n*sizeof(T)));
    }
    void deallocate(T* p,size_t){ ++deallocs; ::operator delete(p); }
    size_t max_size() const { return 1024; }
    A& operator=(const A& o){ id=o.id; return *this; }
    A& operator=(A&& o){ id=o.id; return *this; }
    bool operator==(const A& o) const { return id==o.id; }
    bool operator!=(const A& o) const { return id!=o.id; }
    friend void swap(A& x,A& y){ int t=x.id; x.id=y.id; y.id=t; }
};

struct Fragile {
    int v;
    Fragile(int x=0):v(x){}
    Fragile(const Fragile& o):v(o.v){ if(++copies==throw_copy_at) throw 1; }
    Fragile& operator=(const Fragile& o){ v=o.v; return *this; }
};

int main(){
    {
        using Al = A<int,CopyT>;
        std::vector<int,Al> a(Al(1)), b(Al(1));
        a.push_back(1); a.push_back(2);
        b.reserve(8); b.push_back(9);
        int before=allocs;
        b=a;
        std::printf("cap=%d %d %d\n", b.get_allocator().id, (int)b.size(), allocs==before);
    }
    {
        using Al = A<int,CopyT>;
        std::vector<int,Al> a(Al(1)), b(Al(2));
        a.push_back(5); b.push_back(7);
        fail_alloc=true;
        int caught=0;
        try { b=a; } catch (const std::bad_alloc&) { caught=1; }
        fail_alloc=false;
        std::printf("allocfail=%d %d %d\n", caught, b.get_allocator().id, (int)b.size());
    }
    {
        using Al = A<int,MoveFalseT>;
        std::vector<int,Al> a(Al(3)), b(Al(3));
        a.push_back(42);
        int* p=&a[0];
        b=std::move(a);
        std::printf("movetransfer=%d %d %d %d\n", b.get_allocator().id, (int)b.size(), b[0], &b[0]==p);
    }
    {
        using Al = A<int,SwapT>;
        std::vector<int,Al> a(Al(4)), b(Al(5));
        a.push_back(10); b.push_back(20);
        int* pa=&a[0]; int* pb=&b[0];
        swap(a,b);
        std::printf("swap=%d %d %d %d %d %d\n", a.get_allocator().id, b.get_allocator().id,
                    *pa,*pb, &b[0]==pa, &a[0]==pb);
    }
    {
        using Al = A<Fragile,CopyT>;
        std::vector<Fragile,Al> a(Al(1)), b(Al(2));
        a.push_back(Fragile(1)); a.push_back(Fragile(2));
        b.push_back(Fragile(9));
        copies=0; throw_copy_at=2;
        int caught=0;
        try { b=a; } catch(int) { caught=1; }
        throw_copy_at=-1;
        std::printf("copythrow=%d %d %d\n", caught, b.get_allocator().id, (int)b.size());
    }
    std::printf("balance=%d\n", allocs==deallocs);
    return 0;
}
