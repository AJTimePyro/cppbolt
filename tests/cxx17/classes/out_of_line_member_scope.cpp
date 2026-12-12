#include <cstdio>

namespace ns {

struct Plain {
    typedef int I;
    I with_default(I x = I(3));
};

int Plain::with_default(I x) {
    I local = x + 1;
    return local;
}

struct Outer {
    struct Inner {
        typedef int J;
        J bump(J x);
    };
};

Outer::Inner::J Outer::Inner::bump(J x) {
    return x + 1;
}

template <class T>
struct Box {
    typedef T value_type;
    value_type get(value_type v) const noexcept(true);
};

template <class T>
typename Box<T>::value_type Box<T>::get(value_type v) const noexcept(true) {
    value_type copy = v;
    return copy;
}

} // namespace ns

int main() {
    ns::Plain p;
    ns::Outer::Inner inner;
    ns::Box<long> box;
    std::printf("%d %d %ld\n", p.with_default(), inner.bump(4), box.get(7L));
    return 0;
}
