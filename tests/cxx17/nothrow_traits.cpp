#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

struct Safe {
    Safe() noexcept {}
    Safe(const Safe&) noexcept {}
    Safe(Safe&&) noexcept {}
    Safe& operator=(const Safe&) noexcept { return *this; }
    Safe& operator=(Safe&&) noexcept { return *this; }
};

struct Risky {
    Risky() {}
    Risky(const Risky&) noexcept {}
    Risky(Risky&&) noexcept(false) {}
    Risky& operator=(const Risky&) noexcept { return *this; }
    Risky& operator=(Risky&&) noexcept(false) { return *this; }
};

struct NoCopy {
    NoCopy() noexcept {}
    NoCopy(const NoCopy&) = delete;
    NoCopy(NoCopy&&) noexcept {}
};

struct Aggregate {
    int value;
};

static_assert(std::is_swappable_v<int>);
static_assert(std::is_nothrow_swappable_v<int>);
static_assert(std::is_swappable_with_v<int&, int&>);
static_assert(std::is_nothrow_swappable_with_v<int&, int&>);

int main() {
    std::printf("construct=%d%d%d%d\n", (int)std::is_nothrow_default_constructible<Safe>::value,
                (int)std::is_nothrow_constructible<Safe, int>::value,
                (int)std::is_nothrow_constructible<Risky, int>::value,
                (int)std::is_copy_constructible<NoCopy>::value);
    std::printf("copy_move=%d%d%d%d\n", (int)std::is_nothrow_copy_constructible<Safe>::value,
                (int)std::is_nothrow_move_constructible<Safe>::value,
                (int)std::is_nothrow_move_constructible<Risky>::value,
                (int)std::is_nothrow_move_constructible_v<NoCopy>);
    std::printf("assign=%d%d%d%d\n", (int)std::is_nothrow_copy_assignable<Safe>::value,
                (int)std::is_nothrow_move_assignable<Safe>::value,
                (int)std::is_nothrow_move_assignable<Risky>::value,
                (int)std::is_nothrow_assignable_v<Aggregate&, int>);
    std::printf("destruct=%d%d\n", (int)std::is_destructible<Safe>::value,
                (int)std::is_nothrow_destructible_v<Aggregate>);
    std::printf("swap=%d%d%d%d\n", (int)std::is_swappable<Aggregate>::value,
                (int)std::is_nothrow_swappable<Aggregate>::value,
                (int)std::is_swappable<Safe>::value,
                (int)std::is_nothrow_swappable<Risky>::value);
    std::printf("vectorswap=%d%d\n", (int)std::is_swappable<std::vector<bool> >::value,
                (int)std::is_nothrow_swappable<std::vector<bool> >::value);
}
