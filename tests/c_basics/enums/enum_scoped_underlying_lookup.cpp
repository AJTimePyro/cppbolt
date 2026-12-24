#include <cstdio>

namespace Narrow { enum E : unsigned char { Small = 7 }; }
namespace Wide { enum E : unsigned long long { Penultimate = 18446744073709551614ULL, Last }; }

namespace Narrow { static_assert(sizeof(E) == 1); }
namespace Wide { static_assert(sizeof(E) == 8); }
namespace Outer {
    namespace Wide { enum E : unsigned short { Local = 3 }; }
    static_assert(sizeof(Wide::E) == 2);
    static_assert(sizeof(::Wide::E) == 8);
}

enum GlobalWidth : long long {};
struct Record { long long value; };
namespace Narrow {
    enum GlobalWidth : unsigned char {};
    enum Record : unsigned char {};
    static_assert(sizeof(::Record) == 8);
}
static_assert(sizeof(GlobalWidth) == 8);
static_assert(sizeof(Record) == 8);

namespace Imported {
    using namespace Narrow;
    static_assert(sizeof(E) == 1);
}

enum Signed : long long { Min = 1LL << 63, Max = 9223372036854775807LL };
static_assert(Min < 0);
enum Unsigned : unsigned long long { HighBit = 1ULL << 63 };
static_assert(HighBit > 0);
enum NestedShift : unsigned long long { Shifted = (1ULL << 32) << 31 };
static_assert(Shifted > 0);

int main() {
    std::printf("%llu %lld\n", (unsigned long long)Wide::Last, (long long)Max);
}
