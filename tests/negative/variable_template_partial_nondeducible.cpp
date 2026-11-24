template<class T> constexpr bool flag = false;
template<class T> constexpr bool flag<typename T::type> = true;

int main() {}
