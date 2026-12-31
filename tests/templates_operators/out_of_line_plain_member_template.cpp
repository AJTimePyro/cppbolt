// An out-of-line definition of a plain (non-template) class's member
// template must instantiate like an in-class definition.
#include <iostream>
#include <string>

struct Loc {
    template <class CT, class Tr, class Al>
    bool operator()(const std::basic_string<CT, Tr, Al>& a,
                    const std::basic_string<CT, Tr, Al>& b) const;
};

template <class CT, class Tr, class Al>
bool Loc::operator()(const std::basic_string<CT, Tr, Al>& a,
                     const std::basic_string<CT, Tr, Al>& b) const {
    return a < b;
}

struct MyTraits : std::char_traits<char> {};

int main() {
    Loc loc;
    std::string s("a"), t("b");
    std::basic_string<char, MyTraits> u("a"), v("b");
    std::cout << loc(s, t) << loc(t, s) << loc(u, v) << "\n";
}
