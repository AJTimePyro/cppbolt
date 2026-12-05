constexpr int bad() { return 1 / 0; }
template<int N> struct T {};
T<bad()> x;
int main() {}
