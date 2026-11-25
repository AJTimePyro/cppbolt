template<class T> int value = 1;
static_assert(noexcept(value<1>));
int main() {}
