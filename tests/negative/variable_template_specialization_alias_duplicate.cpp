template<class T, class U = void> int value = 0;
using Integer = int;
template<> int value<int, void> = 1;
template<> int value<Integer> = 2;

int main() {}
