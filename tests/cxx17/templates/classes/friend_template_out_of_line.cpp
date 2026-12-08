#include <cstdio>
#include <vector>

template <class T, class C = std::vector<T>> class MyQ;
template <class T, class C> bool operator==(const MyQ<T, C>& x, const MyQ<T, C>& y);
template <class T, class C> bool operator<(const MyQ<T, C>& x, const MyQ<T, C>& y);

template <class T, class C>
class MyQ {
protected:
    C c;
public:
    MyQ(C x) : c(x) {}
    template <class T1, class C1>
    friend bool operator==(const MyQ<T1, C1>& x, const MyQ<T1, C1>& y);
    template <class T1, class C1>
    friend bool operator<(const MyQ<T1, C1>& x, const MyQ<T1, C1>& y);
};

template <class T, class C>
bool operator==(const MyQ<T, C>& x, const MyQ<T, C>& y) { return x.c == y.c; }
template <class T, class C>
bool operator<(const MyQ<T, C>& x, const MyQ<T, C>& y) { return x.c < y.c; }

int main() {
    MyQ<int> a(std::vector<int>{1, 2});
    MyQ<int> b(std::vector<int>{1, 3});
    std::printf("%d %d\n", (a == b) ? 1 : 0, (a < b) ? 1 : 0);
    return (! (a == b) && (a < b)) ? 0 : 1;
}
