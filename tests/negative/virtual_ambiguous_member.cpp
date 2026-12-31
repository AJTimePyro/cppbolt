struct V { int v; };
struct B1 : virtual V { int x; };
struct B2 : virtual V { int x; };
struct D : B1, B2 {};
int main() { D d; return d.x; }
