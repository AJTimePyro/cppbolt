struct Inner {
    int v = 3;
    Inner() = delete;
    Inner(int x) : v(x) {}
};
struct Outer { Inner in{}; };

int main() { Outer o; return o.in.v; }
