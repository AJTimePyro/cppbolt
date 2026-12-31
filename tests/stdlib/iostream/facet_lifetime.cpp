#include <locale>
#include <cstdio>

// Pins the documented lifetime contract: facets are never destroyed
// and each locale::global swap leaks the previous global locale
// object. libstdc++/libc++ destroy facets by reference counting;
// cppbolt deliberately does not (see docs/stdlib/iostream.md).
static int destroyed = 0;

struct Counting : std::ctype<char> {
    ~Counting() { ++destroyed; }
};

int main() {
    {
        std::locale loc(std::locale::classic(), new Counting);
        printf("has=%d destroyed_in_scope=%d\n",
               (int)std::has_facet<std::ctype<char>>(loc), destroyed);
    }
    printf("destroyed_after_scope=%d\n", destroyed);
    std::locale prev = std::locale::global(std::locale::classic());
    printf("prev_is_classic=%d destroyed_after_global=%d\n",
           (int)(prev == std::locale::classic()), destroyed);
    std::locale posix("POSIX");
    std::locale with_facet(std::locale::classic(), new Counting);
    printf("posix_eq_classic=%d facet_eq_classic=%d\n",
           (int)(posix == std::locale::classic()),
           (int)(with_facet == std::locale::classic()));
    return 0;
}
