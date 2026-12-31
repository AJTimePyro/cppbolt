#include <cstdio>
#include <bitset>

template <class T>
struct Proxy {
    int* p;
    unsigned long long m;
    operator bool() const { return (*p & (int)m) != 0; }
    bool operator~() const { return !static_cast<bool>(*this); }
    int operator+() const { return 41; }
    Proxy& operator=(bool x) { if (x) *p |= (int)m; else *p &= ~(int)m; return *this; }
    Proxy& operator=(const Proxy& o) { return operator=(static_cast<bool>(o)); }
};

static long long sink_ll(Proxy<int> r) { return (long long)(~r); }
static bool sink_ref(const bool& b) { return b; }

int main() {
    int v = 0xA5;
    Proxy<int> r;
    r.p = &v;
    r.m = 128;
    std::printf("sz_not=%zu sz_plus=%zu not=%d plus=%d\n", sizeof(~r), sizeof(+r), (int)(~r), +r);
    bool b = ~r;
    long long x = ~r;
    std::printf("b=%d x=%lld ll=%lld ref=%d cmp=%d\n", (int)b, x, sink_ll(r), (int)sink_ref(~r), (int)((~r) == false));
    r = ~r;
    std::printf("assign_not v=%d expect=37\n", v);
    r = !r;
    std::printf("assign_bang v=%d expect=165\n", v);
    std::bitset<8> bs(0xA5ULL);
    std::bitset<8>::reference ref = bs[0];
    ref = ~ref;
    std::printf("bs=%s expect=10100100\n", bs.to_string().c_str());
    return 0;
}
