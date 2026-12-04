template<class T, class U> constexpr int value = 0;
template<class T, class U> constexpr int value<T**, U> = 1;
template<class T, class U> constexpr int value<T, U*> = 2;

int main() { return value<int**, int*>; }
