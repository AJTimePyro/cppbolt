// locale::operator() is a member template over the string type
// ([locale.cons], libc++ __locale): custom traits/allocator strings must
// work, and the classic string/wstring controls must be unchanged.
#include <iostream>
#include <locale>
#include <string>

struct MyTraits : std::char_traits<char> {};

template <class T>
struct MyAlloc : std::allocator<T> {
    template <class U>
    struct rebind {
        using other = MyAlloc<U>;
    };
    MyAlloc() = default;
    template <class U>
    MyAlloc(const MyAlloc<U>&) {}
};

int main() {
    std::locale loc = std::locale::classic();
    std::string a("apple"), b("banana");
    std::basic_string<char, MyTraits> c("cherry"), d("date");
    std::basic_string<char, std::char_traits<char>, MyAlloc<char>> e("egg"), f("fig");
    std::wstring g(L"grape"), h(L"hat");
    std::cout << loc(a, b) << loc(b, a) << loc(c, d) << loc(e, f) << loc(g, h) << "\n";
}
