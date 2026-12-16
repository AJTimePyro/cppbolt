#include <cstdio>
#include <type_traits>

int main() {
    std::printf("%d %d %d\n",
                (int)std::is_same<const char(&)[6], const char[6]>::value,
                (int)std::is_same<const char(&)[6], const char(&)[6]>::value,
                (int)std::is_same<const char[6], const char[6]>::value);

    typedef int arr3[3];
    typedef const char (&ref6)[6];
    arr3 a = {1, 2, 3};
    const char lit[6] = "hello";
    ref6 r = lit;
    std::printf("%d %d %s\n", (int)sizeof(a), (int)sizeof(r), r);
}
