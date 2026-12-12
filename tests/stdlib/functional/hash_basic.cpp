#include <cstddef>
#include <cstdio>
#include <functional>
#include <string>

enum Color { Red, Green };
enum class Scoped : int { One = 1, Two = 2 };

struct Custom {};

int main() {
    std::hash<int> hi;
    std::hash<unsigned> hu;
    std::hash<long long> hll;
    std::hash<float> hf;
    std::hash<double> hd;
    std::hash<int*> hp;
    std::hash<std::nullptr_t> hn;
    std::hash<Color> he;
    std::hash<Scoped> hs;
    std::hash<std::string> hstr;

    int value = 0;
    std::printf("stable: %d %d %d %d %d\n", hi(42) == hi(42), hu(42u) == hu(42u),
                hll(42) == hll(42), hf(1.5f) == hf(1.5f), hd(1.5) == hd(1.5));
    std::printf("pointer: %d %d %d\n", hp(&value) == hp(&value), hp(&value) == hp(nullptr),
                hn(nullptr) == hn(nullptr));
    std::printf("enum: %d %d\n", he(Red) == he(Red), hs(Scoped::One) == hs(Scoped::One));
    std::printf("string: %d %d\n", hstr(std::string("abc")) == hstr(std::string("abc")),
                hstr(std::string("abc")) == hstr(std::string("abd")));
    std::printf("zero: %d %d\n", hf(0.0f) == hf(-0.0f), hd(0.0) == hd(-0.0));
    std::printf("differs: %d\n", hi(1) != hi(2));
    return 0;
}
