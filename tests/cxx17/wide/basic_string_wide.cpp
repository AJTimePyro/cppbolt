#include <stdexcept>
#include <string>
#include <string_view>
#include <cstdlib>
#include <cstdio>
#include <functional>

static char lower_of(char c) { return (c >= 'A' && c <= 'Z') ? (char)(c - 'A' + 'a') : c; }

struct NoCaseTraits : std::char_traits<char> {
    static bool eq(char a, char b) { return lower_of(a) == lower_of(b); }
    static bool lt(char a, char b) { return lower_of(a) < lower_of(b); }
    static int compare(const char* s1, const char* s2, std::size_t n) {
        for (std::size_t i = 0; i < n; ++i) {
            if (lt(s1[i], s2[i])) return -1;
            if (lt(s2[i], s1[i])) return 1;
        }
        return 0;
    }
};

struct CountingAlloc {
    typedef char value_type;
    int id;
    CountingAlloc() : id(0) {}
    explicit CountingAlloc(int i) : id(i) {}
    template <class U> struct rebind { typedef CountingAlloc other; };
    char* allocate(std::size_t n) {
        return static_cast<char*>(std::malloc(n));
    }
    void deallocate(char* p, std::size_t) { std::free(p); }
};
inline bool operator==(const CountingAlloc& a, const CountingAlloc& b) { return a.id == b.id; }
inline bool operator!=(const CountingAlloc& a, const CountingAlloc& b) { return a.id != b.id; }

int main() {
    std::wstring w = L"hi";
    w += L"!";
    w.push_back(L'?');
    std::u16string u = u"ab";
    u.insert(1, 2, u'x');
    std::u32string u32 = U"xyz";
    u32.erase(1, 1);
    int wide_ok = (int)(w.size() == 4 && w[0] == L'h' && w.compare(L"hi!?") == 0 &&
                        w.find(L'!') == 2 && w.substr(1, 2) == L"i!" &&
                        u.size() == 4 && u[1] == u'x' && u32.size() == 2 && u32[1] == U'z');

    std::string s = "hello";
    std::string_view sv = s;
    std::string back(sv);
    int view_ok = (int)(sv.size() == 5 && sv[1] == 'e' && back == "hello" &&
                        std::string_view("hello!") == s + "!" &&
                        s.find(std::string_view("ll")) == 2 &&
                        s.find_first_of(std::string_view("ol")) == 2 &&
                        s.find_last_of('l') == 3);

    typedef std::basic_string<char, NoCaseTraits> CiString;
    CiString ci = "HeLLo";
    int traits_ok = (int)(ci == CiString("hello") && ci.compare("HELLO") == 0 &&
                          ci.find('L') == 2);

    typedef std::basic_string<char, std::char_traits<char>, CountingAlloc> AString;
    AString as("hi", CountingAlloc(7));
    AString mv(std::move(as));
    AString other("yo", CountingAlloc(9));
    mv = AString("zz", CountingAlloc(9));
    int alloc_ok = (int)(mv.get_allocator().id == 7 && mv == AString("zz", CountingAlloc(7)) &&
                         as.size() == 0);

    std::string moved_from_test = "abc";
    std::string moved_to = std::move(moved_from_test);
    int move_ok = (int)(moved_to == "abc" && moved_from_test.size() == 0);

    int misc_ok = (int)('x' + std::string("yz") == "xyz" &&
                        std::to_wstring(42) == L"42" &&
                        std::hash<std::wstring>()(L"hi") == std::hash<std::wstring>()(std::wstring(L"hi")) &&
                        std::string("abc").at(1) == 'b' &&
                        std::string({'a', 'b'}) == "ab");

    std::printf("%d %d %d %d %d %d\n", wide_ok, view_ok, traits_ok, alloc_ok, move_ok, misc_ok);
    return 0;
}
