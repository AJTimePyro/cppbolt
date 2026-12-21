#include <cstdio>
#include <utility>

template <typename T>
struct Box { T value; };

template <std::size_t... I>
int count(std::index_sequence<I...>) { return (int)sizeof...(I); }

template <std::size_t... I>
int boxed(Box<std::index_sequence<I...>>) { return (int)sizeof...(I); }

template <std::size_t... I>
int underlying(std::integer_sequence<std::size_t, I...>) { return (int)sizeof...(I); }

template <std::size_t... I>
using inner_seq = std::integer_sequence<std::size_t, I...>;

template <std::size_t... I>
using outer_seq = inner_seq<I...>;

template <std::size_t... I>
int chained(outer_seq<I...>) { return (int)sizeof...(I); }

int main() {
    std::printf("%d %d %d %d %d\n",
        count(std::index_sequence<0, 1, 2>{}),
        boxed(Box<std::index_sequence<0, 1, 2>>{}),
        count(std::index_sequence<>{}),
        underlying(std::integer_sequence<std::size_t, 0, 1>{}),
        chained(outer_seq<0, 1>{}));
    return 0;
}
