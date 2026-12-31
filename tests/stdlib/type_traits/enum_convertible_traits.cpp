#include <iostream>
#include <string>
#include <type_traits>

enum E { A = 65, B };
enum class Sc { X = 1 };
enum class ScChar : char { Y = 2 };

static void P(const char* n, bool v) { std::cout << n << "=" << v << "\n"; }

int main() {
    P("u_char", std::is_convertible<E, char>::value);
    P("u_int", std::is_convertible<E, int>::value);
    P("u_long", std::is_convertible<E, long>::value);
    P("u_bool", std::is_convertible<E, bool>::value);
    P("u_unsigned", std::is_convertible<E, unsigned>::value);
    P("u_short", std::is_convertible<E, short>::value);
    P("u_float", std::is_convertible<E, float>::value);
    P("u_double", std::is_convertible<E, double>::value);
    P("u_const_char", std::is_convertible<const E, char>::value);
    P("u_string", std::is_convertible<E, std::string>::value);
    P("u_self", std::is_convertible<E, E>::value);
    P("u_voidptr", std::is_convertible<E, void*>::value);
    P("u_charptr", std::is_convertible<E, char*>::value);
    P("sc_int", std::is_convertible<Sc, int>::value);
    P("sc_char", std::is_convertible<Sc, char>::value);
    P("sc_bool", std::is_convertible<Sc, bool>::value);
    P("scchar_char", std::is_convertible<ScChar, char>::value);
    P("char_u", std::is_convertible<char, E>::value);
    P("int_u", std::is_convertible<int, E>::value);
    P("int_char", std::is_convertible<int, char>::value);
    P("as_char_u", std::is_assignable<char&, E>::value);
    P("as_int_sc", std::is_assignable<int&, Sc>::value);
    P("as_u_int", std::is_assignable<E&, int>::value);
    P("as_sc_int", std::is_assignable<Sc&, int>::value);
    P("as_u_u", std::is_assignable<E&, E>::value);
    P("as_sc_sc", std::is_assignable<Sc&, Sc>::value);
    P("is_enum_u", std::is_enum<E>::value);
    P("is_enum_sc", std::is_enum<Sc>::value);
    P("u_sc", std::is_convertible<E, Sc>::value);
    P("sc_u", std::is_convertible<Sc, E>::value);
    P("ctor_u0", std::is_constructible<E>::value);
    P("ctor_uint", std::is_constructible<E, int>::value);
    P("ctor_uu", std::is_constructible<E, E>::value);
    P("ctor_sc0", std::is_constructible<Sc>::value);
    P("ctor_scint", std::is_constructible<Sc, int>::value);
    P("ctor_scsc", std::is_constructible<Sc, Sc>::value);
    P("copy_u", std::is_copy_constructible<E>::value);
    P("swap_u", std::is_swappable<E>::value);
}
