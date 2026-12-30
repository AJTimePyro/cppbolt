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
struct NsdmiAssign { int x = 0; };
struct NsdmiBrace { int x{}; };
struct NsdmiWraps { NsdmiAssign a; };
struct NsdmiDefaulted { int x = 0; NsdmiDefaulted() = default; };
int nsdmi_side() { return 0; }
constexpr int nsdmi_const() { return 0; }
int nsdmi_global;
struct NsdmiCall { int x = nsdmi_side(); };
struct NsdmiConstCall { int x = nsdmi_const(); };
struct NsdmiGlobal { int x = nsdmi_global; };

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
    // Any NSDMI defeats trivial default construction, but not trivial
    // copyability; pairs are (default_constructible, copyable).
    std::printf("%d %d %d %d %d %d %d %d %d %d\n",
      (int)std::is_trivially_default_constructible_v<NsdmiAssign>,
      (int)std::is_trivially_copyable_v<NsdmiAssign>,
      (int)std::is_trivially_default_constructible_v<NsdmiBrace>,
      (int)std::is_trivially_copyable_v<NsdmiBrace>,
      (int)std::is_trivially_default_constructible_v<NsdmiWraps>,
      (int)std::is_trivially_copyable_v<NsdmiWraps>,
      (int)std::is_trivially_default_constructible_v<NsdmiDefaulted>,
      (int)std::is_trivially_copyable_v<NsdmiDefaulted>,
      (int)std::is_trivially_default_constructible_v<NsdmiAssign[3]>,
      (int)std::is_trivially_copyable_v<NsdmiAssign[3]>);
    std::printf("%d %d %d %d %d %d\n",
      (int)std::is_trivially_default_constructible_v<NsdmiCall>,
      (int)std::is_trivially_copyable_v<NsdmiCall>,
      (int)std::is_trivially_default_constructible_v<NsdmiConstCall>,
      (int)std::is_trivially_copyable_v<NsdmiConstCall>,
      (int)std::is_trivially_default_constructible_v<NsdmiGlobal>,
      (int)std::is_trivially_copyable_v<NsdmiGlobal>);
    return 0;
}
