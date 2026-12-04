#include <cstdio>

struct TrapAddr {
    int v;
    constexpr int* operator&() { return nullptr; }
    constexpr const int* operator&() const { return nullptr; }
};

struct DeletedAddr {
    int v;
    DeletedAddr* operator&() = delete;
};

template <class T>
constexpr T* my_addressof(T& r) noexcept {
    return __builtin_addressof(r);
}

int add_one(int x) { return x + 1; }

constexpr int cg = 42;
constexpr const int* cpg1 = __builtin_addressof(cg);
constexpr const int* cpg2 = my_addressof(cg);
static_assert(cpg1 == cpg2, "constexpr addressof identity");
static_assert(*cpg1 == 42, "constexpr addressof deref");

constexpr TrapAddr cta{99};
constexpr const TrapAddr* cpta = my_addressof(cta);
static_assert(cpta != nullptr, "constexpr addressof ignores overloaded operator&");

int main() {
    TrapAddr a{10};
    const TrapAddr ca{20};
    TrapAddr* pa = __builtin_addressof(a);
    const TrapAddr* pca = my_addressof(ca);
    int* overloaded = &a;

    DeletedAddr d{30};
    DeletedAddr* pd = my_addressof(d);

    int x = 5;
    int& rx = x;
    int* px = __builtin_addressof(rx);
    *px = 6;

    int arr[3] = {1, 2, 3};
    int (*parr)[3] = __builtin_addressof(arr);

    int (*fn)(int) = __builtin_addressof(add_one);

    static_assert(noexcept(__builtin_addressof(a)), "noexcept");

    std::printf("%d %d %d %d %d %d %d\n",
                pa->v,
                pca->v,
                overloaded == nullptr ? 1 : 0,
                pd->v,
                x,
                (*parr)[2],
                fn(4));
    return 0;
}
