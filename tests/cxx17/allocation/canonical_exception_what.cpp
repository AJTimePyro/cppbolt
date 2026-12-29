// Canonical exceptions (bad_cast/bad_alloc/bad_array_new_length thrown
// without <typeinfo>/<new> defining them) caught by-ref as
// std::exception: what() must dispatch instead of trapping on a null
// vptr. The canonical payload carries std::exception's vtable, so
// what() spells "std::exception" here.
#include <cstdio>
#include <exception>

struct B {
    virtual ~B() {}
};
struct D : B {};

int main() {
    B* p = new B;
    try {
        D& d = dynamic_cast<D&>(*p);
        (void)d;
        std::printf("nocatch\n");
    } catch (const std::exception& e) {
        std::printf("bad_cast what=[%s]\n", e.what());
    }
    try {
        char* q = new char[0x7fffffff];
        std::printf("nocatch2 %p\n", (void*)q);
    } catch (const std::exception& e) {
        std::printf("bad_alloc what=[%s]\n", e.what());
    }
    try {
        int* r = new int[0x40000001];
        std::printf("nocatch3 %p\n", (void*)r);
    } catch (const std::exception& e) {
        std::printf("bad_array_new_length what=[%s]\n", e.what());
    }
    std::printf("done\n");
    return 0;
}
