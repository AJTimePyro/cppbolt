template<class T> class A { struct B { struct C { T value; }; }; };
A<int>::B::C object;
int main() {}
