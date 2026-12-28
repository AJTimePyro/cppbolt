struct B { virtual ~B() {} };
struct D : B { int y; };
int main() { D d; B* p = &d; D* q = dynamic_cast<D*>(p); return q ? q->y : -1; }
