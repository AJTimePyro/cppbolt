#include <bitset>
#include <cstdio>
#include <string>
#include <type_traits>

// C++17 signature surface (N4659 [bitset]): member presence and the
// proxy-returning subscript types, pinned at compile time.
int main() {
    std::bitset<8> b;
    const std::bitset<8>& cb = b;
    static_assert(std::is_same<decltype(b[0]), std::bitset<8>::reference>::value,
                  "non-const operator[] returns reference");
    static_assert(!std::is_same<decltype(cb[0]), bool>::value,
                  "const operator[] must not return bool in C++17");
    static_assert(std::is_convertible<decltype(cb[0]), bool>::value,
                  "const operator[] result converts to bool");
    static_assert(!std::is_same<decltype(cb[0]), std::bitset<8>::reference>::value,
                  "const proxy differs from mutable proxy");
    static_assert(std::is_same<decltype(b.count()), std::size_t>::value, "count");
    static_assert(std::is_same<decltype(b.to_string()), std::string>::value, "to_string");
    static_assert(std::is_same<decltype(b.to_ulong()), unsigned long>::value, "to_ulong");
    static_assert(std::is_same<decltype(b.to_ullong()), unsigned long long>::value, "to_ullong");
    static_assert(std::is_same<decltype(b.size()), std::size_t>::value, "size");
    static_assert(std::is_same<decltype(b.test(0)), bool>::value, "test returns bool");
    static_assert(std::is_same<decltype(b.set()), std::bitset<8>&>::value, "set returns *this");
    static_assert(std::is_same<decltype(b.flip()), std::bitset<8>&>::value, "flip returns *this");
    static_assert(std::is_same<decltype(~b), std::bitset<8>>::value, "operator~ returns bitset");
    static_assert(std::is_same<decltype(b << 1), std::bitset<8>>::value, "operator<< returns bitset");

    b.set(3);
    std::printf("%d %d %d\n", (int)cb[3], (int)cb[0], (int)b[3]);
    return 0;
}
