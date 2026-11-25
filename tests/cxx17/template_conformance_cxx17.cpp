#include <stdio.h>

// Namespace-scope globals read a constant-initialized variable template.
template <typename T> constexpr int vt_value = sizeof(T);
int g_ordered = vt_value<int>;
constexpr int g_constant = vt_value<int>;

// Partial ordering ignores an unused, defaulted template parameter.
template <typename T> struct Box {};
template <typename T, typename Unused = int> int pick(T) { return 1; }
template <template <typename> class F, typename T> int pick(F<T>) { return 2; }

// Dependent default template-template argument.
struct Traits {
    template <typename T> struct Inner { static constexpr int value = sizeof(T); };
};
template <typename Tr, template <typename> class C = Tr::template Inner>
struct Use { static constexpr int value = C<int>::value; };

// Out-of-class primary and `template <> template <>` specialization.
template <typename C> struct S {
    template <typename T> static int val;
};
template <typename C> template <typename T>
int S<C>::val = sizeof(C) + sizeof(T);
template <typename C> struct Q {
    template <typename T> static constexpr int val = 1;
};
template <> template <> constexpr int Q<int>::val<char> = 99;

// Constant expression contexts folding variable templates and sizeof.
template <typename T> constexpr int extent = sizeof(T);
template <int N, typename T = char[N]> struct Arr {
    static constexpr int size = sizeof(T);
};
constexpr int dbl(int x) { return x * 2; }
constexpr int choose(int x) {
    if (x > 2) return 10;
    return 20;
}
template <typename T, int N = dbl(sizeof(T))> struct Dbl {
    static constexpr int value = N;
};
template <typename T, int N = choose(sizeof(T))> struct Pick {
    static constexpr int value = N;
};
template <short N, int M = sizeof(N)> struct ShortSize {
    static constexpr int value = M;
};
char fn(long);
template <typename T, int N = sizeof(fn(0))> int call_size(T) { return N; }
double fn(int);

// Unqualified sibling member alias template inside a member alias template.
template <class A, class B> struct same { static constexpr bool value = false; };
template <class A> struct same<A, A> { static constexpr bool value = true; };
template <class T> struct Alloc {
    template <class U> using rebind = Alloc<U>;
};
template <class A> struct MyTraits {
    template <class U> using rebind_alloc = typename A::template rebind<U>;
    template <class U> using rebind_traits = MyTraits<rebind_alloc<U>>;
};

int main() {
    int array[extent<int>];
    int failures = 0;
    failures += (g_ordered == sizeof(int) && g_constant == sizeof(int)) ? 0 : 1;
    failures += (pick(Box<int>{}) == 2) ? 0 : 1;
    failures += (Use<Traits>::value == sizeof(int)) ? 0 : 1;
    failures += (S<char>::val<int> == 1 + sizeof(int)) ? 0 : 1;
    failures += (Q<int>::val<char> == 99) ? 0 : 1;
    failures += (sizeof(array) == 4 * sizeof(int)) ? 0 : 1;
    failures += (Arr<7>::size == 7) ? 0 : 1;
    failures += (Dbl<int>::value == 2 * sizeof(int)) ? 0 : 1;
    failures += (Pick<int>::value == 10 && Pick<char>::value == 20) ? 0 : 1;
    failures += (ShortSize<1>::value == sizeof(short)) ? 0 : 1;
    failures += (call_size(1) == 1) ? 0 : 1;
    failures += same<MyTraits<Alloc<int>>::rebind_traits<char>,
                     MyTraits<Alloc<char>>>::value ? 0 : 1;
    printf("conformance=%d\n", failures);
    return failures;
}
