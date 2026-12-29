#include <bitset>
#include <cstdio>

static void take_cref(const std::bitset<8>::__const_reference& r) {
    std::printf("cref=%d\n", (int)r);
}

int main() {
    const std::bitset<8> cb;
    take_cref(cb[3]);

    std::bitset<8> nb;
    nb[2] = true;
    std::bitset<8>::reference rr(nb[2]);
    std::printf("ref=%d\n", (int)rr);

    std::bitset<8>::__const_reference cr(cb[1]);
    std::printf("ccref=%d\n", (int)cr);
    return 0;
}
