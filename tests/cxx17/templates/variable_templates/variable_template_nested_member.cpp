namespace ns {
template<class A> struct Outer {
    template<class B> struct Inner {
        template<class C> static constexpr int value = sizeof(A) + sizeof(B);
        template<class C> static constexpr int local_part = 1;
        template<class C> static constexpr int local_part<C*> = sizeof(A) + sizeof(B) + sizeof(C);
    };
};
template<class X> template<class Y> template<class Z>
constexpr int Outer<X>::Inner<Y>::value<Z*> = sizeof(X) + sizeof(Y) + sizeof(Z);
}

template<int N> struct NumOuter {
    template<class... Ts> struct NumInner {
        template<class U> static constexpr int sum = N + sizeof...(Ts);
    };
};
template<int K> template<class... Us> template<class V>
constexpr int NumOuter<K>::NumInner<Us...>::sum<V*> = K + sizeof...(Us) + sizeof(V);

static_assert(ns::Outer<char>::Inner<short>::value<int> == sizeof(char) + sizeof(short));
static_assert(ns::Outer<char>::Inner<short>::value<int*> == sizeof(char) + sizeof(short) + sizeof(int));
static_assert(ns::Outer<char>::Inner<short>::local_part<int*> == sizeof(char) + sizeof(short) + sizeof(int));
static_assert(NumOuter<10>::NumInner<char, int>::sum<short*> == 12 + sizeof(short));

int main() {
    return ns::Outer<char>::Inner<short>::value<int*> == sizeof(char) + sizeof(short) + sizeof(int) ? 0 : 1;
}
