#include <cstdio>

template <typename T>
struct Base {
    int val;
    int foo(T v) { return (int)v; }
    template <typename U>
    U conv(U v) { return v; }
};

template <typename T>
struct Mid : Base<T> {
    int foo(T v) { return (int)v + 1; }
};

template <typename T>
struct Derived : Mid<T> {
    int bar(T v) { return this->Base<T>::foo(v); }
    int via_template_kw(T v) { return this->Base<T>::template conv<int>(v); }
    int via_explicit_args(T v) { return this->Base<T>::conv<int>(v); }
    int via_qualified_template_kw(T v) { return Base<T>::template conv<int>(v); }
};

template <typename T>
struct ViaAlias : Base<T> {
    using __base = Base<T>;
    int get_val() { return this->__base::val; }
    int set_val(T v) {
        this->__base::val = (int)v;
        return this->__base::foo(v);
    }
    int via_alias_template_kw(T v) { return __base::template conv<int>(v); }
};

struct Delegating {
    int x;
    template <typename T>
    Delegating(T v) : x((int)v) {}
    Delegating() : Delegating(42) {}
};

template <typename T>
struct Box { using type = T; };

template <typename T>
using Alias = typename Box<T>::type;

template <typename T, typename U>
struct Pair {
    T first;
    U second;
    Pair(T a, U b) : first(a), second(b) {}
};

template <typename T>
struct Defaults {
    int f(Pair<T, int> p = Pair<T, int>(T(), 7)) { return p.second; }
};

int main() {
    Derived<int> d;
    Delegating del;
    Defaults<int> def;
    ViaAlias<int> via;
    std::printf("%d %d %d %d %d %d %d %d %d %d\n", d.bar(41), del.x, (int)Alias<int>(9), def.f(),
                d.via_template_kw(5), d.via_explicit_args(6), via.set_val(41), via.get_val(),
                d.via_qualified_template_kw(7), via.via_alias_template_kw(8));
    return 0;
}
