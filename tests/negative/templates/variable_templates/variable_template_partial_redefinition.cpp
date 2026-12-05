template<class T> constexpr int value = 0;
template<class T> constexpr int value<T*> = 1;
template<class U> constexpr int value<U*> = 2;

int main() {}
