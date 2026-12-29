#include <bitset>
#include <cstdio>

int main() {
    const std::bitset<8> cb;
    std::bitset<8>::reference r(cb[3]);
    std::printf("%d\n", (int)r);
    return 0;
}
