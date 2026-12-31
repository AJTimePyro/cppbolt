template <class T>
struct S {
    using Base = T;
    Base::type x;
};

struct A { using type = int; };

int main() {
    S<A> s;
    return s.x;
}
