#include <cstdio>
template<class T> struct Box {
    T value;
    Box(T n) : value(n) {}
};
Box(int) -> Box<long long>;
int main() {
    Box box{3};
    std::printf("%d %d\n", static_cast<int>(sizeof(box.value)), static_cast<int>(box.value));
}
