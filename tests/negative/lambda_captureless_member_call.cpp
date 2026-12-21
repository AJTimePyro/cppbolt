struct A { int x; int g() { return 1; } void f() { auto l = []{ return g(); }; (void)l(); } };
int main() { A a; a.f(); return 0; }
