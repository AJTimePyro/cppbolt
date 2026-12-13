int main() {
  int x = 1;
  if constexpr (x) {
    return 1;
  }
  return 0;
}
