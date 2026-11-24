#include <stdio.h>
#include <type_traits>

template<class T> constexpr bool enabled = sizeof(T) > 1;
template<class T> struct Limits { static constexpr int value = sizeof(T) + 2; };

template<class T, class U = T, bool Enabled = enabled<U>,
         int N = Limits<U>::value, int M = (Enabled ? N + 1 : N)>
struct Selector {
    static constexpr int value = M;
};
template<class T, class U, int N, int M>
struct Selector<T, U, false, N, M> {
    static constexpr int value = -M;
};

template<class T, bool B = enabled<T>> using Selected = Selector<T, T, B>;
template<class T, int N = Limits<T>::value, int M = N + 1>
int compute(T) { return M; }

template<class T, int N = Limits<T>::value, class U>
int with_deduction(U) { return N + sizeof(U); }

struct Data { static constexpr int size = 13; using type = short; };
template<class T, class U = typename T::type, int N = T::size + sizeof(U)>
int pick(T, int) { return N; }
template<class T> int pick(T, long) { return -1; }

template<class T, bool B = static_cast<bool>(T::size)>
struct Converted { static constexpr bool value = B; };
static_assert(Converted<Data>::value);

namespace flags {
template<class T> constexpr int level = 5;
template<class T, int N = level<T>> struct Config { static constexpr int value = N; };
}
namespace other { template<class T> constexpr int level = 9; }
static_assert(flags::Config<int>::value == 5);

static_assert(Selector<char>::value == -3);
static_assert(Selected<int>::value == 7);
static_assert(Selector<int, char>::value == -3);
static_assert(Selector<char, char, true, 4>::value == 5);
static_assert(std::is_same<Selector<int, int, true, 6, 7>, Selector<int>>::value);
static_assert(std::is_same<Selector<char>, Selector<char, char, false, 3, 3>>::value);

int main() {
    printf("%d %d %d %d %d %d %d\n", compute('x'), compute(0), compute<int, Limits<int>::value>(0),
           pick(Data{}, 0), pick(0, 0), pick<int, int, 8>(0, 0), with_deduction<char>('x'));
}
