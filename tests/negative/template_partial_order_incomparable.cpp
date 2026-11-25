template<class A, class B> struct Select;
template<class T, class U> struct Select<T*, U> {};
template<class T, class U> struct Select<T, U**> {};

Select<int*, int**> ambiguous;
int main() {}
