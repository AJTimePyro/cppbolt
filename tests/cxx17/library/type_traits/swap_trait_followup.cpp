#include <cstdio>
#include <type_traits>

struct NoMove {
    NoMove() {}
    NoMove(const NoMove&) = delete;
    NoMove(NoMove&&) = delete;
    NoMove& operator=(const NoMove&) = delete;
    NoMove& operator=(NoMove&&) = delete;
};
void swap(NoMove&, NoMove&) noexcept {}

struct ThrowSwap {
    int v;
};
void swap(ThrowSwap& a, ThrowSwap& b) noexcept(false) {
    int t = a.v;
    a.v = b.v;
    b.v = t;
}

struct Left {
    int v;
};
struct Right {
    int v;
};
void swap(Left&, Right&) noexcept {}

int main() {
    std::printf("nomove=%d%d custom=%d%d hetero=%d%d\n",
                (int)std::is_swappable<NoMove>::value,
                (int)std::is_nothrow_swappable<NoMove>::value,
                (int)std::is_swappable<ThrowSwap>::value,
                (int)std::is_nothrow_swappable<ThrowSwap>::value,
                (int)std::is_swappable_with<Left, Right>::value,
                (int)std::is_swappable_with<Right, Left>::value);
}
