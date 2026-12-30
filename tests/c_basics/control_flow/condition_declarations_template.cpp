#include <cstdio>

template <class T>
int f(int v) {
    if (typename T::type x = v) return (int)x;
    return -1;
}

template <class T>
int g(int v) {
    int total = 0;
    while (typename T::type x = v) {
        total += (int)x;
        break;
    }
    return total;
}

struct Wrap {
    typedef int type;
};

int main() {
    std::printf("dep %d\n", f<Wrap>(42));
    std::printf("dep0 %d\n", f<Wrap>(0));
    std::printf("wdep %d\n", g<Wrap>(7));
    return 0;
}
