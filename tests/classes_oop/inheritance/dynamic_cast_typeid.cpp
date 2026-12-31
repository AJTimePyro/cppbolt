#include <typeinfo>
#include <cstdio>

struct B { virtual ~B() {} int b = 1; };
struct D : B { int d = 2; };

int main() {
    D d;
    B& rb = d;
    D& rd = dynamic_cast<D&>(rb);
    std::printf("ref=%d\n", rd.d);
    B bobj;
    try {
        B& rb2 = bobj;
        D& rd2 = dynamic_cast<D&>(rb2);
        std::printf("no-throw %d\n", rd2.d);
    } catch (const std::bad_cast&) {
        std::printf("bad_cast\n");
    }
    std::printf("tid_dyn=%d tid_static=%d tid_diff=%d\n",
                (int)(typeid(rb) == typeid(D)), (int)(typeid(B) == typeid(B)), (int)(typeid(B) != typeid(D)));
    std::printf("tid_int=%d tid_long_diff=%d tid_ptr=%d\n",
                (int)(typeid(int) == typeid(int)), (int)(typeid(int) != typeid(long)),
                (int)(typeid(D*) == typeid(D*)));
    std::printf("tid_nonpoly=%d\n", (int)(typeid(42) == typeid(int)));
    return 0;
}
