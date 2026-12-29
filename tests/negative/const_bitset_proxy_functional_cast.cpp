#include <bitset>
#include <cstdio>

int main() {
    const std::bitset<8> cb;
    int x = (int)std::bitset<8>::reference(cb[3]);
    std::printf("%d\n", x);
    return 0;
}
