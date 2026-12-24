struct B {
    int b;
};
struct L : B {};
struct R : B {};
struct D : L, R {};

int main() {
    D d;
    B* p = &d;
    return p ? 0 : 1;
}
