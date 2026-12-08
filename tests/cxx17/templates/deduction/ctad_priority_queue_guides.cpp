#include <cstdio>
#include <functional>
#include <type_traits>
#include <vector>

struct MyAlloc {};

template <class T>
struct __is_allocator : std::false_type {};
template <>
struct __is_allocator<MyAlloc> : std::true_type {};

template <class T>
struct __has_input_it : std::false_type {};
template <class T>
struct __has_input_it<T*> : std::true_type {};

template <class T, class = void>
struct __is_container : std::false_type {};
template <class T>
struct __is_container<T, std::void_t<typename T::value_type>> : std::true_type {};

template <class T, class C = std::vector<T>, class Comp = std::less<T>>
struct MyPQ {
    C c;
    Comp comp;
    MyPQ() {}
    MyPQ(const Comp& x, const C& y) : c(y), comp(x) {}
    MyPQ(const Comp& x, const C& y, const MyAlloc&) : c(y), comp(x) {}
    template <class It>
    MyPQ(It f, It l) : c(f, l) {}
    template <class It>
    MyPQ(It f, It l, const Comp& x) : c(f, l), comp(x) {}
    template <class It>
    MyPQ(It f, It l, const MyAlloc&) : c(f, l) {}
    template <class It>
    MyPQ(It f, It l, const Comp& x, const MyAlloc&) : c(f, l), comp(x) {}
    template <class It>
    MyPQ(It f, It l, const Comp& x, const C& y, const MyAlloc&) : c(y), comp(x) {}
    T top() { return *c.begin(); }
};

// (Comp, C)
template <class Comp, class C,
          std::__enable_if_t<!__is_allocator<Comp>::value && !__has_input_it<Comp>::value, int> = 0>
MyPQ(Comp, C) -> MyPQ<typename C::value_type, C, Comp>;

// (It, It, Comp = Comp(), C = C())
template <class It, class Comp = std::less<typename std::iterator_traits<It>::value_type>,
          class C = std::vector<typename std::iterator_traits<It>::value_type>,
          std::__enable_if_t<__has_input_it<It>::value && !__is_allocator<Comp>::value && __is_container<C>::value, int> = 0>
MyPQ(It, It, Comp = Comp(), C = C()) -> MyPQ<typename std::iterator_traits<It>::value_type, C, Comp>;

// (Comp, C, Alloc)
template <class Comp, class C, class Alloc,
          std::__enable_if_t<__is_allocator<Alloc>::value && !__has_input_it<Comp>::value, int> = 0>
MyPQ(Comp, C, Alloc) -> MyPQ<typename C::value_type, C, Comp>;

// (It, It, Alloc)
template <class It, class Alloc,
          std::__enable_if_t<__has_input_it<It>::value && __is_allocator<Alloc>::value, int> = 0>
MyPQ(It, It, Alloc)
    -> MyPQ<typename std::iterator_traits<It>::value_type, std::vector<typename std::iterator_traits<It>::value_type>,
            std::less<typename std::iterator_traits<It>::value_type>>;

// (It, It, Comp, Alloc)
template <class It, class Comp, class Alloc,
          std::__enable_if_t<__has_input_it<It>::value && __is_allocator<Alloc>::value, int> = 0>
MyPQ(It, It, Comp, Alloc)
    -> MyPQ<typename std::iterator_traits<It>::value_type, std::vector<typename std::iterator_traits<It>::value_type>, Comp>;

// (It, It, Comp, C, Alloc)
template <class It, class Comp, class C, class Alloc,
          std::__enable_if_t<__has_input_it<It>::value && __is_allocator<Alloc>::value, int> = 0>
MyPQ(It, It, Comp, C, Alloc) -> MyPQ<typename std::iterator_traits<It>::value_type, C, Comp>;

int main() {
    int a[3] = {3, 1, 2};
    std::vector<int> v(a, a + 3);
    std::less<int> less;
    MyAlloc al;

    MyPQ pq1(less, v);
    MyPQ pq2(a, a + 3);
    MyPQ pq3(a, a + 3, std::greater<int>());
    MyPQ pq4(less, v, al);
    MyPQ pq5(a, a + 3, al);
    MyPQ pq6(a, a + 3, less, al);
    MyPQ pq7(a, a + 3, less, v, al);

    std::printf("%d %d %d %d %d %d %d\n", pq1.top(), pq2.top(), pq3.top(),
                pq4.top(), pq5.top(), pq6.top(), pq7.top());
    std::printf("%d%d%d%d%d%d%d\n",
                (int)std::is_same<decltype(pq1), MyPQ<int, std::vector<int>, std::less<int>>>::value,
                (int)std::is_same<decltype(pq2), MyPQ<int, std::vector<int>, std::less<int>>>::value,
                (int)std::is_same<decltype(pq3), MyPQ<int, std::vector<int>, std::greater<int>>>::value,
                (int)std::is_same<decltype(pq4), MyPQ<int, std::vector<int>, std::less<int>>>::value,
                (int)std::is_same<decltype(pq5), MyPQ<int, std::vector<int>, std::less<int>>>::value,
                (int)std::is_same<decltype(pq6), MyPQ<int, std::vector<int>, std::less<int>>>::value,
                (int)std::is_same<decltype(pq7), MyPQ<int, std::vector<int>, std::less<int>>>::value);
    return 0;
}
