#include <cstdio>

const int N = 100;
const int M = 100;

template <class T>
struct A {
    static const int N = 3;
    int field_arr[N];
    int f() {
        int arr[N];
        return (int)sizeof(arr) / (int)sizeof(int);
    }
};

template <class T>
struct B {
    static const int M = sizeof(T);
    int g() {
        int arr[M];
        return (int)sizeof(arr) / (int)sizeof(int);
    }
};

template <class T>
struct Outer {
    int f() {
        int arr[N];
        return (int)sizeof(arr) / (int)sizeof(int);
    }
};

template <class T>
struct ShadowLocal {
    static const int N = 3;
    int f() {
        const int N = 5;
        int arr[N];
        return (int)sizeof(arr) / (int)sizeof(int);
    }
};

int main() {
    A<int> a;
    B<double> b;
    Outer<int> o;
    ShadowLocal<int> s;
    std::printf("A=%d F=%d B=%d O=%d S=%d\n",
                a.f(),
                (int)sizeof(a.field_arr) / (int)sizeof(int),
                b.g(),
                o.f(),
                s.f());
    return 0;
}
