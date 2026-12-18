#include <cstdio>

struct S {
    enum E { A = 1, B = 5 };
    enum class F : int { C = 7 };
    E e;
    F f;
    int sum() { return A + S::A + S::E::A; }
};

int main() {
    S s;
    s.e = S::B;
    s.f = S::F::C;
    std::printf("%d %d %d %d %d\n", s.e, (int)s.f, s.sum(), S::A, S::E::B);
    return 0;
}
