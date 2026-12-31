#include <string>
#include <cstdio>

int main() {
    try { std::string s = "abc"; (void)s.at(9); std::printf("at=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("at=oor\n"); }
    try { std::string s = "abc"; (void)s.substr(9); std::printf("substr=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("substr=oor\n"); }
    std::printf("survived\n");
    return 0;
}
