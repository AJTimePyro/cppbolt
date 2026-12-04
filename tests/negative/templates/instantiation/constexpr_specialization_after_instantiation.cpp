constexpr int rv = 9;
template<const int& R> struct Ref { static constexpr int get() { return 1; } };
int value = Ref<rv>::get();
template<> struct Ref<rv> { static constexpr int get() { return 2; } };
int main() {}
