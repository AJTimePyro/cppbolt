#include <cstdio>

int free_pick(int) { return 1; }
char free_pick(...) { return 2; }

int ptr_pick(const char*) { return 1; }
char ptr_pick(...) { return 2; }

int two_pick(int, int) { return 1; }
char two_pick(int, ...) { return 2; }

struct S {};

struct Detect {
    static int test(int);
    static char test(...);
};

template <class T>
struct HasType {
    template <class U>
    static int test(typename U::type*);
    template <class U>
    static char test(...);
    static constexpr bool value = sizeof(test<T>(nullptr)) == sizeof(int);
};

struct WithType {
    using type = int;
};

struct MemberVariadic {
    int f(int) const { return 10; }
    char f(...) const { return 20; }
};

static_assert(sizeof(Detect::test(0)) == sizeof(int), "exact beats ellipsis");
static_assert(sizeof(Detect::test(nullptr)) == sizeof(char), "ellipsis fallback");
static_assert(sizeof(ptr_pick(nullptr)) == sizeof(int), "nullptr conv beats ellipsis");
static_assert(sizeof(ptr_pick(S{})) == sizeof(char), "unconvertible falls back to ellipsis");
static_assert(sizeof(two_pick(1, 2)) == sizeof(int), "fixed param beats ellipsis");
static_assert(HasType<WithType>::value, "sfinae selects non-ellipsis");
static_assert(!HasType<S>::value, "sfinae falls back to ellipsis");

int main() {
    MemberVariadic mv;
    std::printf("%d %d %d %d\n",
                free_pick(5),
                HasType<WithType>::value ? 1 : 0,
                HasType<S>::value ? 1 : 0,
                mv.f(1));
    return 0;
}
