#include <iostream>
#include <sstream>
#include <locale>
#include <cstdio>

// A user ctype<wchar_t> facet whose widen is observable: digits would
// become '#', 'a' would become '@'. Generated text (numbers, hex,
// boolalpha, doubles) must bypass widen like num_put does, while
// genuine narrow-to-wide conversions (char insertion and the
// const char* inserter) still widen.
struct WideCtype : std::ctype<wchar_t> {
protected:
    wchar_t do_widen(char c) const override {
        if (c >= '0' && c <= '9') return L'#';
        if (c == 'a') return L'@';
        return std::ctype<wchar_t>::do_widen(c);
    }
};

static void show(const char* label, std::wostringstream& os) {
    std::wstring s = os.str();
    printf("%s len=%zu: ", label, s.size());
    for (wchar_t c : s) printf("%04x ", (unsigned)c);
    printf("\n");
}

int main() {
    std::locale loc(std::locale::classic(), new WideCtype);
    { std::wostringstream os; os.imbue(loc); os << 123; show("int", os); }
    { std::wostringstream os; os.imbue(loc); os << 'a'; show("char", os); }
    { std::wostringstream os; os.imbue(loc); os << "a1"; show("cstr", os); }
    { std::wostringstream os; os.imbue(loc); os << std::boolalpha << true; show("bool", os); }
    { std::wostringstream os; os.imbue(loc); os << 1.5; show("double", os); }
    { std::wostringstream os; os.imbue(loc); os << std::hex << 255; show("hex", os); }
    return 0;
}
