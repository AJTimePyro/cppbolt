struct V { int v; };
struct B1 : virtual V { int b1; };
struct D : B1 {};
int main() { D obj; V* pv = &obj; B1* pb1 = static_cast<B1*>(pv); return pb1->b1; }
