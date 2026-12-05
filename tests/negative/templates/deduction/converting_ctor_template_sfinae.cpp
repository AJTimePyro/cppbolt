#include <type_traits>

template <class T>
struct Ptr {
    T* p;
    Ptr(T* x) : p(x) {}
    template <class U, class = typename std::enable_if<std::is_same<T, const U>::value>::type>
    Ptr(const Ptr<U>& o) : p(o.p) {}
};

int main() {
    const int v = 1;
    Ptr<const int> p(&v);
    Ptr<int> bad = p;
    return 0;
}
