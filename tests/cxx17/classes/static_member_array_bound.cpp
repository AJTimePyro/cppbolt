#include <cstdio>
const int n = 9;
struct Base { static const int n = 3; };
struct A : Base {
    int direct() { int a[n + 1]; return sizeof(a); }
    int local() { const int n = 2; int a[n]; return sizeof(a); }
    int outside();
    struct Inner { int outer() { int a[n]; return sizeof(a); } };
};
int A::outside() { int a[n]; return sizeof(a); }
struct Late { int direct() { int a[n]; return sizeof(a); } static const int n = 5; };
int main() {
    A a;
    A::Inner b;
    Late l;
    std::printf("%d %d %d %d %d\n", a.direct(), a.local(), a.outside(), b.outer(), l.direct());
}
