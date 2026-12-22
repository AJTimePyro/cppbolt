#include <cstdio>

struct Bits {
    unsigned value;
    Bits(unsigned v) : value(v) {}
    Bits& operator&=(const Bits& other) {
        value &= other.value;
        return *this;
    }
    Bits& operator<<=(int shift) {
        value <<= shift;
        return *this;
    }
    Bits& operator>>=(int shift) {
        value >>= shift;
        return *this;
    }
};

Bits& operator&=(Bits& target, unsigned mask) {
    target.value &= mask;
    return target;
}

int main() {
    Bits a(0xF0);
    Bits b(0x3C);
    a &= b;
    std::printf("%u\n", a.value);
    a <<= 2;
    std::printf("%u\n", a.value);
    a >>= 3;
    std::printf("%u\n", a.value);
    operator&=(a, 0x0F);
    std::printf("%u\n", a.value);
    return 0;
}
