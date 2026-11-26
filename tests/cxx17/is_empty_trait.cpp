#include <cstdio>

struct Empty {};
class EmptyClass {};
struct EmptyFinal final {};

struct EmptyWithStatic {
    static int s;
    static constexpr int cs = 42;
    using value_type = int;
    void foo() {}
    EmptyWithStatic() {}
    ~EmptyWithStatic() {}
};

struct NonEmpty {
    int x;
};

struct DerivedEmpty : Empty {};
struct DerivedEmptyTwo : Empty, EmptyClass {};
struct DerivedNonEmpty : Empty, NonEmpty {};
struct VirtualClass {
    virtual void f() {}
};
struct DerivedVirtual : VirtualClass {};

enum Color { Red };

template <class T>
struct my_is_empty {
    static constexpr bool value = __is_empty(T);
};

template <class T>
struct Box {
    T val;
};

static_assert(__is_empty(Empty), "empty struct");
static_assert(__is_empty(EmptyClass), "empty class");
static_assert(__is_empty(const Empty), "const empty");
static_assert(__is_empty(EmptyFinal), "final empty");
static_assert(__is_empty(EmptyWithStatic), "static members and non-virtual methods");
static_assert(__is_empty(DerivedEmpty), "derived from empty");
static_assert(__is_empty(DerivedEmptyTwo), "derived from two empty bases");

static_assert(!__is_empty(NonEmpty), "non-empty struct");
static_assert(!__is_empty(DerivedNonEmpty), "derived from non-empty");
static_assert(!__is_empty(VirtualClass), "virtual function");
static_assert(!__is_empty(DerivedVirtual), "derived from virtual");
static_assert(!__is_empty(Box<int>), "instantiated template non-empty");
static_assert(!__is_empty(int), "int");
static_assert(!__is_empty(void), "void");
static_assert(!__is_empty(Empty*), "pointer");
static_assert(!__is_empty(Empty&), "lvalue ref");
static_assert(!__is_empty(Empty&&), "rvalue ref");
static Empty empty_arr[2];
static_assert(!__is_empty(decltype(empty_arr)), "array");
static_assert(!__is_empty(Color), "enum");
static_assert(!__is_empty(decltype(nullptr)), "nullptr_t");

static_assert(my_is_empty<Empty>::value, "template empty");
static_assert(!my_is_empty<NonEmpty>::value, "template non-empty");

int main() {
    std::printf("%d %d %d %d\n",
                __is_empty(Empty) ? 1 : 0,
                __is_empty(DerivedEmpty) ? 1 : 0,
                __is_empty(NonEmpty) ? 1 : 0,
                __is_empty(VirtualClass) ? 1 : 0);
    return 0;
}
