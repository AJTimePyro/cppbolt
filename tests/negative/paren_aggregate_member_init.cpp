// A paren mem-init cannot aggregate-initialize a member in C++17;
// only the brace form may.
struct Agg {
    int a;
    int b;
};

struct D {
    Agg m;
    D() : m(1) {}
};

int main() { D d; return d.m.a; }
