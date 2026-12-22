struct B {
    int b;
};
struct P : private B {};
struct D : P {};

int main() {
    D d;
    B* p = &d;
    return p ? 0 : 1;
}
