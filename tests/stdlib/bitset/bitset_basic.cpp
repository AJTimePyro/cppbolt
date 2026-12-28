#include <bitset>
#include <cstdio>

int main() {
    std::bitset<8> b(0xA5ULL);
    std::printf("%s %d %d %lu %d\n", b.to_string().c_str(), (int)b[0], (int)b.count(), b.to_ulong(), (int)b.test(2));
    b.set(1);
    b.flip(7);
    std::printf("%s %d %d\n", b.to_string().c_str(), (int)b.all(), (int)b.any());
    std::bitset<4> c("1011");
    std::printf("%s %d %d\n", c.to_string().c_str(), (int)(c == std::bitset<4>(11ULL)), (int)(c != std::bitset<4>(11ULL)));
    std::printf("%s %s %s\n", (~c).to_string().c_str(), (c << 1).to_string().c_str(), (c >> 2).to_string().c_str());
    std::bitset<4> d = c & std::bitset<4>(0x9ULL);
    d |= std::bitset<4>(0x2ULL);
    d ^= std::bitset<4>(0x1ULL);
    std::printf("d=%s size=%zu none=%d\n", d.to_string().c_str(), d.size(), (int)d.none());
    std::bitset<100> big(0xFFULL);
    std::printf("big count=%d toull=%llu\n", (int)big.count(), big.to_ullong());
    big.set(99);
    big.reset(0);
    std::printf("big99=%d big0=%d count=%d\n", (int)big.test(99), (int)big.test(0), (int)big.count());
    std::bitset<0> z;
    std::printf("zero size=%zu all=%d any=%d none=%d ulong=%lu\n", z.size(), (int)z.all(), (int)z.any(), (int)z.none(), z.to_ulong());
    std::bitset<65> w;
    w.flip();
    std::printf("w count=%d\n", (int)w.count());
    return 0;
}
