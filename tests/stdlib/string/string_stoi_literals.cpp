#include <string>
#include <cstdio>
namespace std {
int twice_len(const std::string& s) { return 2 * (int)s.size(); }
}  // namespace std
int main() {
    printf("%d %d %d\n", std::stoi("42"), std::stoi(std::string("7")),
           std::twice_len("hi"));
    const char* p = "123";
    printf("%d\n", std::stoi(p));
    std::string s = "hi";
    printf("%s %d\n", s.c_str(), (int)s.size());
    s = "bye";
    s = 'x';
    std::string t;
    t = s;
    printf("%s %s\n", s.c_str(), t.c_str());
    return 0;
}
