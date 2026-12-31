template <class T>
struct S {
    T::type x;
};

struct A { using type = int; };

int main() {
    S<A> s;
    return s.x;
}
