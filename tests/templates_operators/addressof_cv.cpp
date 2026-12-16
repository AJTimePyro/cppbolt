#include <cstdio>
#include <type_traits>

struct Q {
    int m;
};

template <class T> int is_const_int_ptr(T *) {
    return std::is_same<T, const int>::value;
}

template <class T> int is_const_q_ptr(T *) {
    return std::is_same<T, const Q>::value;
}

struct Holder {
    const int member;
    int &ref;
    Holder(int &r) : member(1), ref(r) {}
};

int main() {
    const int c = 3;
    std::printf("decltype=%d deduce=%d\n",
                (int)std::is_same<decltype(&c), const int *>::value, is_const_int_ptr(&c));

    const Q q{};
    std::printf("class=%d\n", is_const_q_ptr(&q));

    int v = 5;
    const int &cr = v;
    std::printf("ref=%d value=%d\n", (int)std::is_same<decltype(&cr), const int *>::value, *&cr);

    Holder h(v);
    std::printf("member=%d\n", (int)std::is_same<decltype(&h.member), const int *>::value);

    int *const pc = &v;
    std::printf("ptr_const=%d\n", (int)std::is_same<decltype(&pc), int *const *>::value);
}
