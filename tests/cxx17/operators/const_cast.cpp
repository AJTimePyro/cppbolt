#include <cstdio>

struct S {
    typedef int I;
};

int main() {
    int value = 5;
    const int* p = &value;
    int* q = const_cast<int*>(p);
    *q = 7;
    std::printf("%d\n", value);

    const int& cr = value;
    int& r = const_cast<int&>(cr);
    r = 8;
    std::printf("%d\n", value);

    int* const cp = &value;
    int* q2 = const_cast<int*>(cp);
    std::printf("%d\n", *q2);

    const S::I& ci = value;
    S::I& i = const_cast<S::I&>(ci);
    i = 9;
    std::printf("%d\n", value);

    int&& rv = const_cast<int&&>(static_cast<int&>(value));
    rv = 10;
    std::printf("%d\n", value);
    return 0;
}
