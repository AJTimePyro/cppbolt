#include <cstdio>

template <class... Ts> struct Tup {
    static const int n = sizeof...(Ts);
};

template <int N> struct W {
    static const int value = N;
};

struct PairLike {
    int first;
    int second;
    PairLike(int a, int b) : first(a), second(b) {}
};

template <class... A> struct MemberInit {
    PairLike q;
    MemberInit() : q(Tup<A...>::n, W<sizeof...(A)>::value) {}
};

template <class... A> struct Delegating {
    PairLike q;
    Delegating(int a) : Delegating(a, Tup<A...>()) {}
    Delegating(int a, Tup<A...>) : q(a, W<sizeof...(A)>::value) {}
};

int main() {
    MemberInit<int, long> m;
    std::printf("member=%d %d\n", m.q.first, m.q.second);
    Delegating<char, short> d(4);
    std::printf("deleg=%d %d\n", d.q.first, d.q.second);
}
