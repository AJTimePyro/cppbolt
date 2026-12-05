template<class T, int N> constexpr int value = 0;
template<class U, int M> constexpr int value<U, M> = 1;

int main() {}
