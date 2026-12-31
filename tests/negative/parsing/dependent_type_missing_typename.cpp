// A dependent qualified type requires `typename` in an alias declaration.
// Member variable declarations are accepted without it (see
// qualified_dependent_typedef.cpp); alias declarations still diagnose.
template <class T> struct A { typedef int type; };
template <class X> struct B { using wrapped = A<X>::type; };
int main() { B<int> b; return 0; }
