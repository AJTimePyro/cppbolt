struct B {
    B(int) {}
};

struct D : B {
    D() : B("hi") {}
};

int main() { D d; return 0; }
