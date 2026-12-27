#include <cstdio>
#include <type_traits>

struct Plain { int x; double y; };
struct MixedAccess { public: int a; private: int b; };
struct WithVirtual { virtual int f(); int x; };
struct UserDtor { ~UserDtor() {} int x; };
struct UserCopy { UserCopy(const UserCopy&) {} int x; };
struct UserDefault { UserDefault() {} int x; };
struct NoDefault { NoDefault(int) {} int x; };
struct DefaultedAll { DefaultedAll() = default; int x; ~DefaultedAll() = default; };
struct DerivedPlain : Plain { int z; };
struct DerivedBadBase : UserCopy { int z; };
struct Moved { Moved(Moved&&) {} int x; };
struct MoveAssigned { MoveAssigned& operator=(MoveAssigned&&) { return *this; } int x; };
enum class Color { Red };

static_assert(std::is_standard_layout_v<Plain>, "plain is standard layout");
static_assert(!std::is_standard_layout_v<MixedAccess>, "mixed access is not");
static_assert(std::is_trivially_copyable_v<Plain>, "plain is trivially copyable");
static_assert(!std::is_trivially_copyable_v<UserDtor>, "user dtor is not");
static_assert(std::is_trivially_default_constructible_v<DefaultedAll>, "defaulted is");

int main() {
    std::printf("%d %d %d %d %d %d %d %d %d %d\n",
      (int)std::is_standard_layout_v<Plain>,
      (int)std::is_standard_layout_v<MixedAccess>,
      (int)std::is_standard_layout_v<WithVirtual>,
      (int)std::is_standard_layout_v<int>,
      (int)std::is_standard_layout_v<int&>,
      (int)std::is_standard_layout_v<DerivedPlain>,
      (int)std::is_trivially_copyable_v<Plain>,
      (int)std::is_trivially_copyable_v<UserDtor>,
      (int)std::is_trivially_copyable_v<UserCopy>,
      (int)std::is_trivially_copyable_v<DerivedBadBase>);
    std::printf("%d %d\n",
      (int)std::is_trivially_copyable_v<Moved>,
      (int)std::is_trivially_copyable_v<MoveAssigned>);
    std::printf("%d %d %d %d %d %d %d\n",
      (int)std::is_trivially_default_constructible_v<Plain>,
      (int)std::is_trivially_default_constructible_v<UserDefault>,
      (int)std::is_trivially_default_constructible_v<NoDefault>,
      (int)std::is_trivially_default_constructible_v<DefaultedAll>,
      (int)std::is_trivially_default_constructible_v<int>,
      (int)std::is_trivially_default_constructible_v<Color>,
      (int)std::is_standard_layout_v<Color>);
    return 0;
}
