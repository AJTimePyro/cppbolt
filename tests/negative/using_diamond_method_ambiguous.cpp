// [namespace.udecl]/18: a using-declaration names A::f, but `this` still
// needs a unique A subobject of Z.
struct A {
    void f() {}
};
struct X : A {};
struct Y : A {};
struct Z : X, Y {
    using X::f;
};
int main() {
    Z z;
    z.f();
    return 0;
}
