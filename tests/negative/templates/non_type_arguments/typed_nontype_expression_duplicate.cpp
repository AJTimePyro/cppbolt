template<auto N> int value = 0;
template<> int value<1L> = 1;
template<> int value<1L + 0> = 2;
int main() {}
