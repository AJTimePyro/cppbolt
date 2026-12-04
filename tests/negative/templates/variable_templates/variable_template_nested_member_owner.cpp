template<class A> struct Outer {
    template<class B> struct Inner {
        template<class C> static constexpr int value = 0;
    };
};
template<class A> template<int B> template<class C>
constexpr int Outer<A>::Inner<B>::value<C*> = 1;
int main() {}
