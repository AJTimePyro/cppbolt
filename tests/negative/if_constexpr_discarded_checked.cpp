int main() {
  if constexpr (false) {
    int x = missing_name;
    (void)x;
  }
  return 0;
}
