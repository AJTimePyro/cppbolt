#include <cstdio>

struct Value {
    int n;
    Value() : n(4) {}
    explicit Value(const Value& other) : n(other.n + 1) {}
};

int main() {
    Value source;
    Value copy(source);
    std::printf("%d\n", copy.n);
}
