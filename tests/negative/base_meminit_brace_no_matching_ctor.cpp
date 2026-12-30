struct B {
    int x;
    B(int v) : x(v) {}
};

struct D : B {
    D() : B{"x", "y"} {}
};

int main() { D d; return d.x; }
