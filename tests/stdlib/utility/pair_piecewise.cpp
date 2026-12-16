#include <cstdio>
#include <string>
#include <tuple>
#include <utility>

template <class T> struct is_lref {
    static const bool value = false;
};
template <class T> struct is_lref<T&> {
    static const bool value = true;
};

template <class T> bool forward_lvalue(T&&) {
    return is_lref<T>::value;
}

int main() {
    std::printf("literal_lvalue=%d\n", (int)forward_lvalue("hello"));

    std::pair<std::string, int> p(std::piecewise_construct, std::forward_as_tuple("world"),
                                 std::forward_as_tuple(5));
    std::printf("p=%s %d\n", p.first.c_str(), p.second);

    std::pair<const int, int> q(std::piecewise_construct, std::forward_as_tuple(1),
                               std::forward_as_tuple(2));
    std::printf("q=%d %d\n", q.first, q.second);

    const char lit[6] = "hello";
    std::pair<std::string, int> r(std::piecewise_construct, std::forward_as_tuple(lit),
                                 std::forward_as_tuple(42));
    std::printf("r=%s %d\n", r.first.c_str(), r.second);
}
