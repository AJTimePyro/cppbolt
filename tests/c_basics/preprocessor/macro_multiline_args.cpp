#include <cstdio>

#define ADD(a, b) ((a) + (b))
#define STR(x) #x
#define CAT(a, b) a##b
#define VARIADIC(first, ...) first

int main() {
    int two = ADD(1,
                  2);
    int three = ADD(1,
                    +
                    2);
    int nested = ADD(ADD(1,
                         2),
                     3);
    const char* text = STR(hello
                           world);
    int pasted = CAT(12,
                     34);
    int variadic = VARIADIC(7,
                            8,
                            9);
    int commented = ADD(4, // first
                        5);
    int blocked = ADD(6, /* second */
                      7);
    int split_name = ADD
                     (8, 9);
    int ordinary = (1 +
                    2);
    const char* paren = "(not a macro";
    std::printf("%d %d %d %s %d %d %d %d %d %d %s\n", two, three, nested, text,
                pasted, variadic, commented, blocked, split_name, ordinary,
                paren);
    return 0;
}
