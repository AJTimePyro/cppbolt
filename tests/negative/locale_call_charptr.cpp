// locale::operator() takes basic_string arguments (member template);
// const char* does not deduce, matching clang/libc++.
#include <locale>

int main() {
    std::locale loc = std::locale::classic();
    return loc("a", "b") ? 0 : 1;
}
