#include <iostream>

template <class T>
struct CurrentInst {
    using type = T;
    CurrentInst::type x;
};

template <class T>
struct ExplicitMember {
    using Base = T;
    typename Base::type x;
};

template <class T>
int explicit_local() {
    using Base = T;
    typename Base::type x = 7;
    return x;
}

struct A { using type = int; };

int main() {
    CurrentInst<int> ci;
    ci.x = 3;
    ExplicitMember<A> em;
    em.x = 5;
    std::cout << ci.x << " " << em.x << " " << explicit_local<A>() << "\n";
    return 0;
}
