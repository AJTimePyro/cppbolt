template <class T> struct A : A<T> { T w; };
A<int> x;
