#include <cstdio>
#include <vector>

// A class owner followed by a member is not necessarily a type-id.
struct S {
    typedef int member_alias;
};

struct C {
    static const int n = 7;
};

// An alias owner is a type prefix even when the member is not registered.
template <class T>
struct Q {
    typedef T* iterator;
};

using M = Q<int>;

// A call that folds to a constant is a non-type argument.
constexpr int good() { return 42; }

template <int N>
struct T {
    static constexpr int value = N;
};

int main() {
    T<good()> g;
    T<C::n> cn;
    std::vector<int> v;
    std::vector<int>::iterator it = v.begin();
    S::member_alias x = 0;
    M::iterator a = 0;
    std::printf("%d %d %d %d\n", g.value, cn.value, x, a == 0);
    (void)it;
    return 0;
}
