#include <cstdio>
#include <vector>

int values = 9;

template<class T> struct Wrapper {
    T values;
    const T& get() const { return values; }
    int from_local() const { static int values = 4; return values; }
};

int main() {
    Wrapper<std::vector<int>> w{{1, 2, 3}};
    std::printf("%d %d\n", static_cast<int>(w.get().size()), w.from_local());
}
