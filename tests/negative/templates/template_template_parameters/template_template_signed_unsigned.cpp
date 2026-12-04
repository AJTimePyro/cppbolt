template <unsigned N> struct UnsignedBox {};
template <template <char> class C> struct SignedParam {};
SignedParam<UnsignedBox> x;
int main() {}
