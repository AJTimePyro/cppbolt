struct B { virtual ~B() {} };
struct D : B { int y; };
int main() { D d; B& rb = d; D& rd = dynamic_cast<D&>(rb); return rd.y; }
