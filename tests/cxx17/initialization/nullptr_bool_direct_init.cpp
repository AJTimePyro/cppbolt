#include <cstdio>
#include <cstddef>
#include <type_traits>

bool f(bool b) { return b; }

int main() {
  bool b(nullptr);
  bool c = 0;
  c = 0;
  bool d{nullptr};
  std::printf("b=%d c=%d d=%d f=%d\n", (int)b, (int)c, (int)d, (int)f(0));
  std::printf("constructible=%d convertible=%d assignable=%d\n",
              (int)std::is_constructible<bool, std::nullptr_t>::value,
              (int)std::is_convertible<std::nullptr_t, bool>::value,
              (int)std::is_assignable<bool&, std::nullptr_t>::value);
}
