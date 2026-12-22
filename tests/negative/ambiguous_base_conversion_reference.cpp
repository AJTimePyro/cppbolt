struct B {
    int b;
};
struct L : B {};
struct R : B {};
struct D : L, R {};

int main() {
    D d;
    B& r = d;
    (void)r;
    return 0;
}
