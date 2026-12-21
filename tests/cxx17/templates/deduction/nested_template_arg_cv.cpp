#include <cstdio>
#include <type_traits>
#include <utility>

template <class A, class B>
struct Q {};

template <class A, class B>
int from_q(Q<A, B>*) {
    return std::is_same<A, const int>::value ? 1 : 2;
}

template <class A, class B>
int from_pair(std::pair<A, B>*) {
    return std::is_same<A, const int>::value ? 1 : 2;
}

int main() {
    Q<const int, int> q;
    std::pair<const int, int> p(1, 2);
    std::printf("%d %d\n", from_q(&q), from_pair(&p));
    return 0;
}
