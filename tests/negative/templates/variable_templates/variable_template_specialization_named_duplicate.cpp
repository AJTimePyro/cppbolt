constexpr long one = 1;
template<auto N> int value = 0;
template<> int value<one> = 1;
template<> int value<1L> = 2;

int main() {}
