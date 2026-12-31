struct A { int x; template<typename T> A(T v) : A(v) {} };
int main() { A a(1); return a.x; }
