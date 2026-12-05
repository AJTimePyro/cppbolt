#include <cstdio>
namespace N {
    struct B {
        friend int tag(const B&) { return 71; }
        B& operator=(const B&) { return *this; }
    };
    struct D : B {
        D& operator=(const D& o) { B::operator=(o); return *this; }
    };
}

template <class T> int call(T value) { return tag(value); }

int main() {
    N::D d;
    std::printf("base=%d\n", call(d));
    const N::B& ref = d;
    std::printf("ref=%d\n", call(ref));
    return 0;
}
