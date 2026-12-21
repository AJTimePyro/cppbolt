#include <cstdio>
#include <type_traits>

struct Arg {};
struct DArg : Arg {};

struct R {
  R& operator=(Arg) & { return *this; }
  R& operator=(DArg) && { return *this; }
};

int main() {
  int failures = 0;
  if (!std::is_assignable<R&, Arg>::value) ++failures;
  if (std::is_assignable<R, Arg>::value) ++failures;
  if (std::is_assignable<R&&, Arg>::value) ++failures;
  if (!std::is_assignable<R&&, DArg>::value) ++failures;
  if (!std::is_assignable<R&, DArg>::value) ++failures;
  std::printf("ref_qualified_assign=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
