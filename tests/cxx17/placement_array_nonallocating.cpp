#include <cstdio>
#include <new>

static unsigned char buf[512];
static int ctors, dtors, throw_at;

struct S { int v; S():v(ctors) { if (ctors==throw_at) throw 7; ++ctors; } ~S(){ ++dtors; } };
struct alignas(64) A { int v; A():v(ctors++){} ~A(){ ++dtors; } };

static void fill() { for (int i = 0; i < 512; ++i) buf[i] = (unsigned char)0xAA; }
static int guards(int from, int to) {
    for (int i = 0; i < from; ++i) if (buf[i] != (unsigned char)0xAA) return 0;
    for (int i = to; i < 512; ++i) if (buf[i] != (unsigned char)0xAA) return 0;
    return 1;
}

int main() {
    fill();
    int *ip = new (buf + 16) int[3];
    ip[0] = 10; ip[1] = 20; ip[2] = 30;
    std::printf("P %d %d %d %d %d\n", ip == (int*)(buf+16), ip[0], ip[1], ip[2], guards(16, 16 + 3*(int)sizeof(int)));

    fill();
    int *zp = new (buf + 24) int[0];
    std::printf("Z %d %d\n", zp == (int*)(buf+24), guards(24, 24));

    fill();
    ctors = 0; dtors = 0; throw_at = -1;
    S* sp = new (buf + 32) S[3];
    std::printf("S %d %d %d %d %d\n", sp == (S*)(buf+32), sp[0].v, sp[1].v, sp[2].v, guards(32, 32 + 3*(int)sizeof(S)));
    sp[2].~S(); sp[1].~S(); sp[0].~S();
    std::printf("Sd %d\n", dtors);

    fill();
    ctors = 0; dtors = 0; throw_at = 0;
    int caught = 0;
    try { new (buf + 48) S[3]; } catch (int x) { caught = x; }
    std::printf("E0 %d %d %d %d\n", caught, ctors, dtors, guards(48, 48 + 3*(int)sizeof(S)));

    fill();
    ctors = 0; dtors = 0; throw_at = 1;
    caught = 0;
    try { new (buf + 64) S[3]; } catch (int x) { caught = x; }
    std::printf("E1 %d %d %d %d\n", caught, ctors, dtors, guards(64, 64 + 3*(int)sizeof(S)));

    fill();
    ctors = 0; dtors = 0; throw_at = 2;
    caught = 0;
    try { new (buf + 96) S[4]; } catch (int x) { caught = x; }
    std::printf("E2 %d %d %d %d\n", caught, ctors, dtors, guards(96, 96 + 4*(int)sizeof(S)));

    fill();
    ctors = 0; dtors = 0; throw_at = -1;
    alignas(64) unsigned char abuf[256];
    for (int i = 0; i < 256; ++i) abuf[i] = (unsigned char)0xCC;
    A* ap = new (abuf) A[2];
    int ag = 1;
    for (int i = 2*(int)sizeof(A); i < 256; ++i) if (abuf[i] != (unsigned char)0xCC) ag = 0;
    std::printf("A %d %d %d %d %d\n", ap == (A*)abuf, (((unsigned long)ap)%64)==0, ap[0].v, ap[1].v, ag);
    ap[1].~A(); ap[0].~A();
    std::printf("Ad %d\n", dtors);

    fill();
    ctors = 0; dtors = 0; throw_at = -1;
    for (int r = 0; r < 3; ++r) {
        S* rp = new (buf + 128) S[2];
        rp[1].~S(); rp[0].~S();
    }
    std::printf("R %d %d %d\n", ctors, dtors, guards(128, 128 + 2*(int)sizeof(S)));
    return 0;
}
