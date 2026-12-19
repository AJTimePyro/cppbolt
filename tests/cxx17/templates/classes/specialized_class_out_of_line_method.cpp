#include <cstdio>

template<class T> struct A {
    template<class U> struct N { U value; N(U n) : value(n) {} };
    using Result = N<T>;
    Result make(T);
};

template<> struct A<int> {
    template<class U> struct N { U value; N(U n) : value(n + 1) {} };
    using Result = N<int>;
    Result make(int);
};

template<class T> typename A<T>::Result A<T>::make(T n) { return Result(n); }
A<int>::Result A<int>::make(int n) { return Result(n * 2); }

int main() {
    A<int> a;
    A<char> b;
    std::printf("%d %c\n", a.make(5).value, b.make('b').value);
}
