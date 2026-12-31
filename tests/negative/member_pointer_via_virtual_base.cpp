struct VB { int vb; };
struct Mid : virtual VB { int m; };
struct Leaf : Mid { int l; };
int main() { Leaf leaf; int Mid::* p = &Mid::vb; return leaf.*p; }
