#include <locale>

// libc++'s ctype<char> specialization declares no do_is virtual
// (is(mask, char) is table-driven), so this override is ill-formed
// there and in libstdc++; cppbolt rejects it too. The wchar_t form
// overriding ctype<wchar_t>::do_is remains valid.
struct CharFacet : std::ctype<char> {
protected:
    bool do_is(std::ctype<char>::mask m, char c) const override {
        return m == std::ctype<char>::alpha;
    }
};

int main() {
    CharFacet f;
    return f.is(std::ctype<char>::alpha, 'a') ? 0 : 1;
}
