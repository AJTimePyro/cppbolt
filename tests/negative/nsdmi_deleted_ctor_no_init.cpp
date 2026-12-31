struct Inner {
    int v = 3;
    Inner() = delete;
};
struct Outer {
    Inner in;
    Outer() {}
};

int main() { Outer o; return o.in.v; }
