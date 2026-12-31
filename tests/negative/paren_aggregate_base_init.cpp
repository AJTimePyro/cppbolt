// A paren mem-init cannot aggregate-initialize a base subobject in C++17;
// only the brace form may.
struct Agg {
    int a;
    int b;
};

struct D : Agg {
    D() : Agg(1, 2) {}
};

int main() { D d; return d.a; }
