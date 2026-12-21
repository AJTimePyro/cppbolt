#include <cstdio>
#include <type_traits>

enum Color { Red, Green };
enum class Scoped { One };

struct FinalClass final {};
struct OpenClass {};

int main() {
    std::printf("enum: %d %d %d\n", std::is_enum<Color>::value, std::is_enum<int>::value,
                std::is_enum<Scoped>::value);
    std::printf("underlying: %d\n", std::is_integral<std::underlying_type<Color>::type>::value);
    std::printf("final: %d %d\n", std::is_final<FinalClass>::value, std::is_final<OpenClass>::value);
    std::printf("conjunction: %d %d\n",
                std::conjunction<std::true_type, std::is_integral<int>>::value,
                std::conjunction<std::true_type, std::is_integral<float>>::value);
    std::printf("disjunction: %d %d\n",
                std::disjunction<std::false_type, std::is_integral<int>>::value,
                std::disjunction<std::false_type, std::is_integral<float>>::value);
    return 0;
}
