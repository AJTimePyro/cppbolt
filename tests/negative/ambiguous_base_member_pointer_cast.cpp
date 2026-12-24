struct B {
    int b;
};
struct L : B {};
struct R : B {};
struct D : L, R {};

int main() {
    D d;
    int B::*mp = &B::b;
    int D::*md = static_cast<int D::*>(mp);
    (void)md;
    (void)d;
    return 0;
}
