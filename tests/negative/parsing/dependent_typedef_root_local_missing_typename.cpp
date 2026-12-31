template <class T>
int f() {
    using Base = T;
    Base::type x = 1;
    return x;
}

struct A { using type = int; };

int main() {
    return f<A>();
}
