#include <cstdio>
#include <type_traits>

struct Tag0 {
    static constexpr int value = 0;
    using type = Tag0;
};
struct Tag1 {
    static constexpr int value = 2;
    using type = Tag1;
};
struct Tag2 {
    static constexpr int value = 4;
    using type = Tag2;
};

int main() {
    std::printf("empty=%d,%d ",
                (int)std::conjunction<>::value,
                (int)std::disjunction<>::value);
    std::printf("c=%d,%d,%d ",
                std::conjunction<Tag1, Tag2>::value,
                std::conjunction<Tag1, Tag0, Tag2>::value,
                (int)std::is_same<std::conjunction<Tag1, Tag2>::type, Tag2>::value);
    std::printf("c_short=%d ",
                (int)std::is_same<std::conjunction<Tag1, Tag0, Tag2>::type, Tag0>::value);
    std::printf("d=%d,%d,%d ",
                std::disjunction<Tag0, Tag1, Tag2>::value,
                std::disjunction<Tag0, Tag0>::value,
                (int)std::is_same<std::disjunction<Tag0, Tag1, Tag2>::type, Tag1>::value);
    std::printf("v=%d,%d,%d,%d\n",
                (int)std::conjunction_v<Tag1, Tag2>,
                (int)std::conjunction_v<Tag1, Tag0>,
                (int)std::disjunction_v<Tag0, Tag1>,
                (int)std::disjunction_v<Tag0, Tag0>);
    return 0;
}
