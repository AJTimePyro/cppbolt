#include <compat/compiler/compiler.h>
#include <cstdio>
#include <detail/bit/invert_if.h>
#include <detail/functional/operations.h>
#include <stdexcept>
#include <string>

int main() {
    int caught = 0;
    try {
        std::__throw_invalid_argument("bad arg");
    } catch (const std::invalid_argument& e) {
        std::printf("invalid: %s\n", e.what());
        caught += 1;
    }
    try {
        std::__throw_overflow_error("too big");
    } catch (const std::overflow_error& e) {
        std::printf("overflow: %s\n", e.what());
        caught += 2;
    }
    std::__identity id;
    std::string word = "keep";
    int flipped = std::__invert_if<true>(0);
    int plain = std::__invert_if<false>(7);
    _LIBCPP_ASSERT_INTERNAL(caught == 3, "internal assert macro must compile");
    _LIBCPP_ASSERT_VALID_INPUT_RANGE(caught == 3, "input range assert macro must compile");
    std::printf("%d %d %d %s %d\n", caught, (int)id(word).size(), flipped == ~0 ? 1 : 0, id(word).c_str(), plain);
    return 0;
}
