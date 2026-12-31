#include <stdexcept>
#include <string>
#include <string_view>
#include <cstdio>

int main() {
    try { std::string s = "abc"; (void)s.at(9); std::printf("at=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("at=oor\n"); }
    try { std::string s = "abc"; (void)s.substr(9); std::printf("substr=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("substr=oor\n"); }
    try { std::string s = "abc"; s.insert(9, "x"); std::printf("insert=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("insert=oor\n"); }
    try { std::string s = "abc"; s.append("xyz", 9, 1); std::printf("append=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("append=oor\n"); }
    try { std::string s = "abc"; s.replace(9, 1, "x"); std::printf("replace=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("replace=oor\n"); }
    try { std::string_view sv = "abc"; (void)sv.at(9); std::printf("sv_at=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("sv_at=oor\n"); }
    try { std::string_view sv = "abc"; (void)sv.substr(9); std::printf("sv_substr=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("sv_substr=oor\n"); }
    std::printf("survived\n");
    return 0;
}
