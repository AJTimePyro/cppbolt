// The parameter names in scope in an out-of-line definition are the
// definition's names, not the in-class declaration's.
#include <cstdio>

struct Plain {
    void show(int);
};

void Plain::show(int x) { std::printf("plain=%d\n", x); }

template <class T>
struct Box {
    void plain(T);
    template <class U>
    U add(U);
};

template <class T>
void Box<T>::plain(T x) { std::printf("box=%d\n", x); }

template <class T>
template <class U>
U Box<T>::add(U u) { return u + T(1); }

int main() {
    Plain p;
    p.show(7);
    Box<int> box;
    box.plain(3);
    std::printf("add=%d\n", box.add(4));
    return 0;
}
