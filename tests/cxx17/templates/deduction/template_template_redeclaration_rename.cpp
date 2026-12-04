template<class> struct Box {};
template<int> struct BoxN {};

template<template<class> class C, class T> int run(C<T>);
template<template<class X> class F, class U> int run(F<U>) { return 1; }

template<class T, class U> int swap_fn(T, U);
template<class U, class T> int swap_fn(U a, T b) { return a + b; }

template<int N, class... Ts> int nttp_fn(BoxN<N>, Ts...);
template<int M, class... Us> int nttp_fn(BoxN<M>, Us...) { return M + (int)sizeof...(Us); }

template<class T, class U = T*> int def_fn(T, U = nullptr);
template<class A, class B> int def_fn(A x, B y) {
    return y ? (int)(sizeof(A) + sizeof(*y)) : (int)sizeof(A);
}

template<class T> auto add1(T x) -> decltype(x + 1);
template<class U> auto add1(U y) -> decltype(y + 1) { return y + 1; }

int helper(int) { return 10; }
template<class T> int target(T);
template<class A> int caller(A x) { return target(x); }
int helper(double) { return 20; }
template<class U> int target(U y) { return helper(y); }

int main() {
    return run(Box<int>{}) == 1
        && swap_fn(1, 2) == 3
        && nttp_fn<3>(BoxN<3>{}, 1, 2) == 5
        && def_fn(1) == sizeof(int)
        && add1(4) == 5
        && caller(1.0) == 20 ? 0 : 1;
}
