#include <cstdio>

template <class T>
struct Box {
    template <class U>
    U add(U u);
};

template <class T>
template <class U>
U Box<T>::add(U u) {
    return u + T(1);
}

int main() {
    Box<int> box;
    std::printf("%d\n", box.add(4));
    std::printf("%.1f\n", box.add(2.5));
    return 0;
}
