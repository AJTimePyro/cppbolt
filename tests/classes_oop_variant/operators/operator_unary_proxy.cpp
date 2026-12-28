#include <cstdio>
#include <bitset>

struct Flag {
    int bits;
    int mask;
    operator bool() const { return (bits & mask) != 0; }
    Flag& operator=(bool x) { if (x) bits |= mask; else bits &= ~mask; return *this; }
    Flag& operator=(const Flag& o) { return operator=(static_cast<bool>(o)); }
};

bool operator~(const Flag& f) { return !static_cast<bool>(f); }
int operator+(const Flag& f) { return f.bits + f.mask; }

int main() {
    Flag f{0xA5, 128};
    std::printf("sz=%zu plus=%d not=%d\n", sizeof(~f), +f, (int)(~f));
    bool b = ~f;
    long long x = ~f;
    std::printf("b=%d x=%lld\n", (int)b, x);
    f = ~f;
    std::printf("after_not bits=%d expect=37\n", f.bits);
    f = !f;
    std::printf("after_bang bits=%d expect=165\n", f.bits);
    std::bitset<8> bs(0xA5ULL);
    std::bitset<8>::reference ref = bs[1];
    ref = ~ref;
    std::printf("bs=%s expect=10100111\n", bs.to_string().c_str());
    return 0;
}
