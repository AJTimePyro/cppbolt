template <typename T>
int bad_break() {
  break;
  return 0;
}

int main() {
  for (int i = 0; i < 1; ++i) {
    bad_break<int>();
  }
  return 0;
}
