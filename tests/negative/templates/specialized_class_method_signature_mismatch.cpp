template<class T> struct A;
template<> struct A<int> { int make(int); };
int A<int>::make(double n) { return static_cast<int>(n); }
int main() { return A<int>{}.make(1); }
