template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr int value = 1;
};
template<int N> struct S { static constexpr int v = N; };
S<(Bomb<int>::value + 0)> s;
