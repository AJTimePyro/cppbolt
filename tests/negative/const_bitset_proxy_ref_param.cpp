#include <bitset>
#include <cstdio>

void take(const std::bitset<8>::reference& r) { (void)r; }

int main() {
    const std::bitset<8> cb;
    take(cb[3]);
    std::printf("ok\n");
    return 0;
}
