#include <cstdio>
#include <map>
#include <vector>

enum Big : long long { BIG = 5000000000LL, BIG_NEG = -5000000000LL };
enum UBig : unsigned long long { UBIG = 10000000000ULL };
enum class ScopedBig : long long { S = 7000000000LL };

Big g = BIG;
UBig gu = UBIG;

Big pass(Big b) { return b; }
long long widen(Big b) { return (long long)b; }
Big pick(bool neg) { return neg ? BIG_NEG : BIG; }

struct Holder {
    Big b;
};

int main() {
    Big local = BIG;
    std::printf("local %lld\n", (long long)local);
    std::printf("param %lld\n", (long long)pass(BIG_NEG));
    std::printf("ret %lld\n", (long long)pick(true));
    std::printf("global %lld\n", (long long)g);
    std::printf("widen %lld\n", widen(BIG_NEG));
    std::printf("ubig %llu\n", (unsigned long long)gu);
    std::printf("scoped %lld\n", (long long)ScopedBig::S);
    std::printf("ternary %lld\n", (long long)(local == BIG ? BIG_NEG : BIG));
    std::printf("direct %lld\n", local);

    std::vector<Big> v;
    v.push_back(BIG);
    v.push_back(BIG_NEG);
    std::printf("vector %lld %lld %d\n", (long long)v[0], (long long)v[1], (int)v.size());

    std::map<Big, int> m;
    m[BIG] = 1;
    m[BIG_NEG] = 2;
    std::printf("map %d %d %d\n", m[BIG], m[BIG_NEG], (int)m.size());

    switch (local) {
        case BIG: std::printf("switch big\n"); break;
        case BIG_NEG: std::printf("switch neg\n"); break;
        default: std::printf("switch other\n"); break;
    }

    Big* arr = new Big[3];
    arr[0] = BIG;
    arr[1] = BIG_NEG;
    arr[2] = BIG;
    std::printf("new[] %lld %lld %d\n", (long long)arr[0], (long long)arr[1], (int)(sizeof(Big) * 3));
    delete[] arr;

    Holder h{BIG_NEG};
    std::printf("member %lld\n", (long long)h.b);

    Big& ref = local;
    ref = BIG_NEG;
    std::printf("ref %lld\n", (long long)local);

    Big cmp = BIG;
    std::printf("cmp %d %d\n", cmp > BIG_NEG ? 1 : 0, BIG_NEG < 0 ? 1 : 0);
    return 0;
}
