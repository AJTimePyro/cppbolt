template<class T> struct A { using NT = T; };
template<class T> struct B { using NT = T*; };
template<class T> struct D : A<T>, B<T> {
    typename D::NT get();
};
int main() { D<int> d; (void)d; }
