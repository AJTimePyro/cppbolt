template<class T> int value = T::missing;
using Declared = decltype(value<int>);
int main() { return value<int>; }
