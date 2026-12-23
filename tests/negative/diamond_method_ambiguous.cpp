// [class.member.lookup]/6.2: A::f is reached through two A subobjects and
// there is no declaration in Z to end the search.
struct A {
    void f() {}
};
struct X : A {};
struct Y : A {};
struct Z : X, Y {};
int main() {
    Z z;
    z.f();
    return 0;
}
