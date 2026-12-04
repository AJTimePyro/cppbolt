#include <cstdio>
int g() { return 7; }
struct S {
    static constexpr int value = 9;
    int got;
    S(int n = value) : got(n) {}
    static int f(int n = value) { return n; }
};
int main() {
    int g = 0;
    int value = g;
    S s;
    S list{};
    std::printf("%d %d %d %d %d\n", ::g(), S::f(), s.got, list.got, value);
}
