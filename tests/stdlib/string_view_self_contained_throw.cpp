#include <string_view>

int main() {
    std::string_view sv("abc");
    int caught = 0;
    try {
        (void)sv.at(10);
    } catch (const std::out_of_range&) {
        ++caught;
    }
    char buf[4];
    try {
        (void)sv.copy(buf, 2, 10);
    } catch (const std::out_of_range&) {
        ++caught;
    }
    try {
        (void)sv.substr(10);
    } catch (const std::out_of_range&) {
        ++caught;
    }
    return caught == 3 ? 0 : 1;
}
