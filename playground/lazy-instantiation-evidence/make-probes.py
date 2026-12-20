from pathlib import Path
p = Path("probes")
header = """#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
"""
def write(name, src, prefix=header):
    (p / (name + ".cpp")).write_text(prefix + src + "\n")
for trait, first, expected in [('conjunction', 'false', 'false'), ('disjunction', 'true', 'true')]:
    alias = f"using X = std::{trait}<std::{first}_type, Bomb<int>>;\n"
    write(f"{trait}_unused", alias + "int main() {}")
    write(f"{trait}_used", alias + f"static_assert(X::value == {expected});\nint main() {{}}")
    write(f"{trait}_v", f"static_assert(std::{trait}_v<std::{first}_type, Bomb<int>> == {expected});\nint main() {{}}")
    needed = 'true' if first == 'false' else 'false'
    write(f"{trait}_needed", f"static_assert(std::{trait}<std::{needed}_type, Bomb<int>>::value);\nint main() {{}}")
write("identity_only", """template<class> struct Envelope {};
using X = Envelope<Bomb<int>>;
int main() {}""")
write("bare_unused", "using X = Bomb<int>;\nint main() {}")
write("bare_pointer", "Bomb<int>* p;\nint main() { return p != nullptr; }")
write("sizeof_needed", "int main() { return sizeof(Bomb<int>); }")
write("conditional", """using X = std::conditional_t<true, int, Bomb<int>>;
static_assert(std::is_same<X, int>::value);
int main() {}""")
det = """template<class T, class = void> struct HasMarker : std::false_type {};
template<class T> struct HasMarker<T, std::void_t<typename T::marker>> : std::true_type {};
struct Missing {};
struct Present { using marker = int; };
template<class T> struct MarkerIsInt : std::is_same<typename T::marker, int> {};
"""
write("detect", det + """template<class T, class = void> struct Eligible : std::false_type {};
template<class T>
struct Eligible<T, std::void_t<std::enable_if_t<
    std::conjunction<HasMarker<T>, MarkerIsInt<T>>::value>>> : std::true_type {};
int main() {
    return Eligible<Missing>::value || !Eligible<Present>::value;
}""")
write("detect_false", det + """template<class T, class = void> struct Eligible : std::false_type {};
template<class T>
struct Eligible<T, std::void_t<std::enable_if_t<
    std::conjunction<HasMarker<T>, Bomb<T>>::value>>> : std::true_type {};
int main() { return Eligible<Missing>::value; }""")
write("detect_control", det + """template<class T, class = void> struct Eligible : std::false_type {};
template<class T>
struct Eligible<T, std::void_t<std::enable_if_t<HasMarker<T>::value>>> : std::true_type {};
int main() { return Eligible<Missing>::value || !Eligible<Present>::value; }""")
write("identity_matches", """namespace N { template<class T, class U = T> struct Box {
    static_assert(sizeof(T) == 0, "Box body instantiated");
}; }
template<class T> using A = N::Box<T>;
template<class, class> struct Same : std::false_type {};
template<class T> struct Same<T, T> : std::true_type {};
static_assert(Same<A<int>, N::Box<int, int>>::value);
int main() {}""")
write("invalid_default", """template<class T, class = typename T::missing> struct Invalid;
using X = std::conjunction<std::false_type, Invalid<int>>;
int main() {}""")
write("invalid_alias", """template<class T> using Invalid = typename T::missing;
using X = std::conjunction<std::false_type, Invalid<int>>;
int main() {}""")
write("detect_overload", det + """template<class T>
std::enable_if_t<std::conjunction<HasMarker<T>, MarkerIsInt<T>>::value, int>
check(T, int) { return 1; }
template<class T> int check(T, ...) { return 0; }
int main() { return check(Missing{}, 0) || !check(Present{}, 0); }""")
write("identity_after_completion", """template<class T, class U = T> struct Box { using type = T; };
template<class T> using A = Box<T>;
template<class, class> struct Same : std::false_type {};
template<class T> struct Same<T, T> : std::true_type {};
static_assert(Same<A<int>, Box<int, int>>::value);
static_assert(std::is_same<A<int>::type, int>::value);
static_assert(Same<Box<int>, Box<int, int>>::value);
int main() {}""")
write("nested_lookup", """template<class> struct Owner { using member = char; };
using X = Owner<Bomb<int>>::member;
static_assert(std::is_same<X, char>::value);
int main() {}""")
write("default_type_name", """template<class T, class U = Bomb<T>> struct Owner {};
using X = Owner<int>;
int main() {}""")
write("default_member_demand", """template<class T, bool = Bomb<T>::value> struct Owner {};
using X = Owner<int>;
int main() {}""")
write("custom_results", """template<int V, class Tag> struct Operand { static constexpr int value = V; using type = Tag; };
using A = Operand<2, int>;
using B = Operand<0, float>;
using C = Operand<3, char>;
using X = std::conjunction<A, B, Bomb<int>>;
using Y = std::disjunction<B, C, Bomb<int>>;
using Z = std::conjunction<A, C>;
static_assert(X::value == 0 && Y::value == 3 && Z::value == 3);
static_assert(std::is_same<X::type, float>::value);
static_assert(std::is_same<Y::type, char>::value);
static_assert(std::is_same<Z::type, char>::value);
int main() {}""")
write("pure_same", """template<class> struct Box { static_assert(sizeof(int*) == 0, "body"); };
""".replace("template<class>", "template<class T>").replace("sizeof(int*)", "sizeof(T)") + """
template<class T> using A = Box<T>;
static_assert(std::is_same<A<int>, Box<int>>::value);
int main() {}""")
write("detect_gate", det + """template<class T, class = void> struct Eligible : std::false_type {};
template<class T>
struct Eligible<T, std::void_t<typename std::conjunction<HasMarker<T>, MarkerIsInt<T>>::type,
                               std::enable_if_t<HasMarker<T>::value>>> : std::true_type {};
int main() { return Eligible<Missing>::value || !Eligible<Present>::value; }""")
write("detect_void_only", det + """template<class T, class = void> struct Eligible : std::false_type {};
template<class T>
struct Eligible<T, std::void_t<typename std::conjunction<HasMarker<T>, MarkerIsInt<T>>::type>>
    : std::conjunction<HasMarker<T>, MarkerIsInt<T>> {};
int main() { return Eligible<Missing>::value || !Eligible<Present>::value; }""")
write("detect_direct", det + """int main() {
    return std::conjunction<HasMarker<Missing>, MarkerIsInt<Missing>>::value
        || !std::conjunction<HasMarker<Present>, MarkerIsInt<Present>>::value;
}""")
write("detect_tail_positive", det + """int main() {
    return !MarkerIsInt<Present>::value || !HasMarker<Present>::value;
}""")
write("conditional_runtime", """using X = std::conditional_t<true, int, Bomb<int>>;
int main() { return !std::is_same<X, int>::value; }""")
write("nested_runtime", """template<class> struct Owner { using member = char; };
using X = Owner<Bomb<int>>::member;
int main() { return !std::is_same<X, char>::value; }""")
write("custom_value_only", """template<int V, class Tag> struct Operand { static constexpr int value = V; using type = Tag; };
using A = Operand<2, int>;
using B = Operand<0, float>;
using C = Operand<3, char>;
using X = std::conjunction<A, B, Bomb<int>>;
using Y = std::disjunction<B, C, Bomb<int>>;
using Z = std::conjunction<A, C>;
static_assert(X::value == 0 && Y::value == 3 && Z::value == 3);
int main() {}""")
write("needed_direct", "int main() { return !std::conjunction<std::true_type, Bomb<int>>::value; }")
write("needed_disj_direct", "int main() { return !std::disjunction<std::false_type, Bomb<int>>::value; }")
write("present_standalone", det + """int main() { return !MarkerIsInt<Present>::value; }""")
write("is_same_simple", "int main() { return !std::is_same<int, int>::value; }")
write("incomplete_alias", """template<class> struct Forward;
using X = std::conjunction<std::false_type, Forward<int>>;
int main() { return X::value; }""")
write("ambiguous_undemanded", """template<class, class> struct Amb;
template<class T> struct Amb<T, int> {};
template<class T> struct Amb<int, T> {};
using X = Amb<int, int>;
int main() {}""")
write("ambiguous_demanded", """template<class, class> struct Amb;
template<class T> struct Amb<T, int> {};
template<class T> struct Amb<int, T> {};
int main() { return sizeof(Amb<int, int>); }""")
write("valid_recursive_pointer", """template<class T> struct Node { Node<T>* next; };
int main() { Node<int> n{}; return n.next != nullptr; }""")
write("field_demand", """template<class T> struct Small { T data[11]; };
template<class T> struct Wrap { T field; };
int main() { return sizeof(Wrap<Small<char>>) != 11; }""")
write("field_bomb_demand", """template<class T> struct Wrap { T field; };
int main() { return sizeof(Wrap<Bomb<int>>); }""")
write("base_bomb_demand", """template<class T> struct Wrap : T {};
int main() { return sizeof(Wrap<Bomb<int>>); }""")
write("alias_only_conditional", """using X = std::conditional_t<true, int, Bomb<int>>;
int main() {}""")
write("alias_only_nested", """template<class> struct Owner { using member = char; };
using X = Owner<Bomb<int>>::member;
int main() {}""")
