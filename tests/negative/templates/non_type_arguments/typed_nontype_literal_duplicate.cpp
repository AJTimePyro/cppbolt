template<auto N> int value = 0;
template<> int value<1L> = 1;
template<> int value<static_cast<long>(1)> = 2;
int main() {}
