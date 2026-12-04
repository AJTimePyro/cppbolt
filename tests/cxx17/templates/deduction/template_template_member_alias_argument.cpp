struct Wrap {
    template <class T>
    using type = T*;
};

template <class U>
struct Outer {
    template <class T>
    using Pointer = T*;
};

template <template <class> class F>
struct Use {
    using type = F<int>;
};

template <class A, class B>
constexpr bool same = false;

template <class A>
constexpr bool same<A, A> = true;

static_assert(same<Use<Wrap::type>::type, int*>);
static_assert(same<Use<Outer<char>::Pointer>::type, int*>);

int main() {
    Use<Wrap::type>::type p = nullptr;
    Use<Outer<char>::Pointer>::type q = nullptr;
    return p != q;
}
