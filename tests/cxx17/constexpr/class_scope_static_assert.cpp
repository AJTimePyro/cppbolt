#include <cstdio>

struct Empty {};

struct Base {
    static constexpr int base_v = 10;
};

struct Plain : Base {
    static constexpr int N = 4;
    static constexpr int E = 7;
    using elem_t = int;

    static_assert(N == 4, "plain member const");
    static_assert(E == 7);
    static_assert(base_v == 10, "inherited const");
    static_assert(sizeof(elem_t) == 4, "member alias");

    struct Nested {
        static constexpr int K = 2;
        static_assert(K == 2, "nested class static_assert");
    };
};

template <class T, int N>
struct Holder {
    using value_type = T;
    static constexpr int count = N;
    static_assert(N > 0, "N must be positive");
    static_assert(sizeof(value_type) >= 1, "size >= 1");

    struct Inner {
        static_assert(sizeof(T) >= 1, "inner template static_assert");
    };
};

template <class T>
struct OnlyEmpty {
    static_assert(__is_empty(T), "must be empty");
    int x;
};

template <class T>
struct Spec {
    static_assert(sizeof(T) == 4, "primary");
    static constexpr int kind = 1;
};

template <class T>
struct Spec<T*> {
    static_assert(sizeof(T*) >= 4, "partial spec");
    static constexpr int kind = 2;
};

template <>
struct Spec<char> {
    static_assert(sizeof(char) == 1, "explicit spec");
    static constexpr int kind = 3;
};

int main() {
    Holder<int, 3> h;
    Holder<int, 3>::Inner in;
    OnlyEmpty<Empty> oe{5};
    (void)h;
    (void)in;
    std::printf("%d %d %d %d %d\n",
                Plain::N,
                Plain::Nested::K,
                oe.x,
                Spec<int>::kind,
                Spec<int*>::kind);
    return 0;
}
