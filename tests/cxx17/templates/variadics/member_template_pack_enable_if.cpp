#include <cstdio>
#include <type_traits>

template <class T, class... Args> inline const bool callable = false;
template <class T, class... Args>
inline const bool callable<T*, Args...> = true;

template <class T>
struct Holder {
    template <class U, class... Args,
              std::enable_if_t<callable<U*, Args...>, int> = 0>
    void call(U*, Args&&...) {}
};

Holder<int> holder;

int main() {
    int value = 1;
    holder.call(&value, 2);
    std::printf("%d\n", value);
}
