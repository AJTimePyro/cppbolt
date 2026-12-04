#include <cstdio>
namespace M { struct Y {}; }
namespace N {
    template <class T> struct W {};
    int pick(W<M::Y>) { return 17; }
}
template <class T> int identify(T) { return 1; }
namespace std { template <class T> int identify(T) { return 2; } }
namespace M { template <class T> int identify(T) { return 3; } }
namespace N { template <class T> int identify(T) { return 4; } }
int main() {
    if (::identify(0) != 1 || std::identify(0) != 2 || M::identify(0) != 3 || N::identify(0) != 4)
        return 1;
    std::printf("sig=%d\n", N::pick(N::W<M::Y>{}));
    return 0;
}
