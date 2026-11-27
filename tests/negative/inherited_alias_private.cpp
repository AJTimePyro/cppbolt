template <class T> struct B {
private:
    template <class U> using secret = U;
};
template <class T> struct D : B<T> {};
using X = D<int>::secret<int>;
int main() { X x = 1; return x == 1 ? 0 : 1; }
