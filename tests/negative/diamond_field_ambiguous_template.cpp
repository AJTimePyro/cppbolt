template <class T> struct A { T x; };
template <class T> struct X : A<T> {};
template <class T> struct Y : A<T> {};
template <class T> struct Z : X<T>, Y<T> {};
int main() { Z<int> z; z.x = 1; }
