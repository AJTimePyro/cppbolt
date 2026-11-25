template <short V> struct Box {};
template <template <int> class C> struct Wrap {};
Wrap<Box> w;
int main() {}
