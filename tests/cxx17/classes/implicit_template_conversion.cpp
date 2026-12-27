#include <cstdio>

template <class T>
struct Wrap {
    T v;
    operator T() const { return v; }
};

template <class T>
struct Flag {
    bool v;
    explicit operator bool() const { return v; }
};

void sink(int x) { std::printf("arg=%d\n", x); }

Wrap<int> make() { return Wrap<int>{7}; }

int main() {
    Wrap<int> w{5};
    sink(w);
    int r = make();
    int b = w + 1;
    int c = static_cast<int>(w);
    int x = w;
    Flag<int> f{true};
    bool fb = static_cast<bool>(f);
    std::printf("%d %d %d %d %d\n", r, b, c, x, (int)fb);
    return 0;
}
