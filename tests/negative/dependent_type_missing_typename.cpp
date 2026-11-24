// A dependent qualified type requires `typename`.
template <class T> struct A { typedef int type; };
template <class X> struct B { A<X>::type value; };
int main() { B<int> b; return b.value; }
