#include <exception>
#include <cstdio>

// Reference dynamic_cast without <typeinfo>: the failure throw uses the
// canonical std::bad_cast identity, catchable as std::exception.
struct B { virtual ~B() {} int b = 1; };
struct D : B { int d = 2; };

int main() {
    D d;
    B& rb = d;
    D& rd = dynamic_cast<D&>(rb);
    printf("down=%d\n", rd.d);
    B bobj;
    B& rb2 = bobj;
    try {
        D& rd2 = dynamic_cast<D&>(rb2);
        printf("no-throw %d\n", rd2.d);
    } catch (const std::exception&) {
        printf("caught=exception\n");
    }
    try {
        D& rd3 = dynamic_cast<D&>(rb2);
        printf("no-throw2 %d\n", rd3.d);
    } catch (...) {
        printf("caught2=all\n");
    }
    return 0;
}
