#include <cstdio>
namespace M { struct Y {}; }
namespace N {
    template <class T> struct W {};
    int pick(W<M::Y>) { return 17; }
}
int main() {
    std::printf("sig=%d\n", N::pick(N::W<M::Y>{}));
    return 0;
}
