#include <cstdio>
#include <memory>
#include <type_traits>

template <class U> struct Fancy { U* p; };

struct FancyPtr {
    typedef int element_type;
    typedef long difference_type;
    int* p;
    FancyPtr(int* q = nullptr) : p(q) {}
    template <class U> using rebind = Fancy<U>;
    static FancyPtr pointer_to(int& r) { return FancyPtr(&r); }
};

struct ImplicitPtr { int* p; };
struct ImplSecond { int* p; };

struct Guarded {
    int value;
    void* operator&() const { return nullptr; }
};

static_assert(std::is_same<std::pointer_traits<int*>::element_type, int>::value, "raw element");
static_assert(std::is_same<std::pointer_traits<int*>::difference_type, std::ptrdiff_t>::value, "raw difference");
static_assert(std::is_same<std::pointer_traits<int*>::rebind<double>, double*>::value, "raw rebind");
static_assert(std::is_same<std::pointer_traits<FancyPtr>::element_type, int>::value, "fancy element");
static_assert(std::is_same<std::pointer_traits<FancyPtr>::difference_type, long>::value, "fancy difference");
static_assert(std::is_same<std::pointer_traits<FancyPtr>::rebind<double>, Fancy<double> >::value, "explicit rebind");
static_assert(std::is_same<std::pointer_traits<ImplicitPtr*>::rebind<ImplSecond>, ImplSecond*>::value, "implicit rebind");
static_assert(std::is_empty<std::allocator<int> >::value, "allocator is empty");
static_assert(!std::is_empty<FancyPtr>::value, "pointer with data is not empty");
static_assert(std::is_empty_v<std::allocator<int> >, "is_empty_v");

int main() {
    Guarded g{41};
    Guarded* pg = std::addressof(g);
    FancyPtr fp = std::pointer_traits<FancyPtr>::pointer_to(pg->value);
    int* raw = std::pointer_traits<int*>::pointer_to(pg->value);
    std::printf("%d %d %d\n", pg->value, *fp.p, *raw);
}
