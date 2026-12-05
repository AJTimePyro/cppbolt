template <int N>
struct OnlyInt {};

OnlyInt<(1LL << 40)> narrowed;

int main() {}
