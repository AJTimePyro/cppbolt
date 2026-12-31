#include <iostream>
#include <locale>
#include <typeinfo>

int main() {
    const std::locale& c = std::locale::classic();
    std::cout << "has_char:" << std::has_facet<std::ctype<char>>(c) << "\n";
    std::cout << "has_wchar:" << std::has_facet<std::ctype<wchar_t>>(c) << "\n";
    std::cout << "has_char16:" << std::has_facet<std::ctype<char16_t>>(c) << "\n";
    std::cout << "has_char32:" << std::has_facet<std::ctype<char32_t>>(c) << "\n";

    try {
        (void)std::use_facet<std::ctype<char16_t>>(c);
        std::cout << "use16:no_throw\n";
    } catch (const std::bad_cast&) {
        std::cout << "use16:bad_cast\n";
    }
    try {
        (void)std::use_facet<std::ctype<char32_t>>(c);
        std::cout << "use32:no_throw\n";
    } catch (const std::bad_cast&) {
        std::cout << "use32:bad_cast\n";
    }

    // Control: user-imbued ctype<char16_t> must still be found.
    std::locale custom(c, new std::ctype<char16_t>());
    std::cout << "custom_has16:" << std::has_facet<std::ctype<char16_t>>(custom) << "\n";
    return 0;
}
