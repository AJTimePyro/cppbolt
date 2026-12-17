#include <cstdio>
#include <functional>
#include <string>

struct S {};
struct D : S {};

int main() {
  std::printf("S dc=%d cc=%d mc=%d ca=%d ma=%d\n",
              (int)std::is_default_constructible<std::hash<S>>::value,
              (int)std::is_copy_constructible<std::hash<S>>::value,
              (int)std::is_move_constructible<std::hash<S>>::value,
              (int)std::is_copy_assignable<std::hash<S>>::value,
              (int)std::is_move_assignable<std::hash<S>>::value);
  std::printf("D dc=%d cc=%d mc=%d\n",
              (int)std::is_default_constructible<std::hash<D>>::value,
              (int)std::is_copy_constructible<std::hash<D>>::value,
              (int)std::is_move_constructible<std::hash<D>>::value);
  std::printf("int=%d ptr=%d str=%d\n",
              (int)std::is_default_constructible<std::hash<int>>::value,
              (int)std::is_default_constructible<std::hash<int*>>::value,
              (int)std::is_default_constructible<std::hash<std::string>>::value);
}
