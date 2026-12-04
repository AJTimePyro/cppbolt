template <class T>
int value = 1;

int used = value<int>;

template <>
int value<int> = 2;

int main() {}
