#include <cstdio>
#include <vector>

struct Box {
    int v;
    Box() : v(7) {}
    int operator[](int) { return v; }
    int operator[](int) const { return 99; }
    int at_const() const { return v; }
};

static void read_const(const Box& b, const std::vector<bool>& bits) {
    std::printf("box=%d bits=%d%d%d%d\n", b[0], (int)bits[0], (int)bits[1], (int)bits[2],
                (int)bits[3]);
}

int main() {
    Box b;
    std::vector<bool> bits{true, false, true, false};
    std::printf("mutable=%d\n", b[0]);
    read_const(b, bits);
    std::printf("front=%d at=%d cbegin=%d\n", (int)bits.front(), (int)bits.at(1),
                (int)*bits.cbegin());
}
