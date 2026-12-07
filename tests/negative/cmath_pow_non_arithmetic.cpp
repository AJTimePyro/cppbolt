#include <cmath>

struct NoConv {};

int main() {
    decltype(std::pow(NoConv{}, int{})) value = 0;
    return (int)sizeof(value);
}
