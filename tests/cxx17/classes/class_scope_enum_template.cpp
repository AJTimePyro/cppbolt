#include <cstdio>

template <class T>
struct S {
    enum E { A = 1, B = 5 };
    enum class SE { X = 7 };
    int g() { return B; }
    E field = B;
};

int main() {
    std::printf("%d %d\n", (int)S<int>::B, (int)S<int>::A);
    std::printf("%d\n", S<int>().g());
    std::printf("%d\n", (int)S<int>::E::B);
    std::printf("%d\n", (int)S<int>::SE::X);
    S<int>::E e = S<int>::B;
    std::printf("%d %d\n", (int)e, (int)S<int>().field);
    switch (e) {
        case S<int>::B:
            std::printf("switch B\n");
            break;
        default:
            std::printf("switch other\n");
            break;
    }
    return 0;
}
