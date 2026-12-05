template<class T> int value = 1;
void f() noexcept(noexcept(value<1>)) {}
int main() {}
