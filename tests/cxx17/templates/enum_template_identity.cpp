#include <cstdio>
#include <vector>

enum Color { Red, Green };

template <class T>
struct Holder {
    static int size() { return (int)sizeof(T); }
};

template <class T>
int size_of(T) {
    return (int)sizeof(T);
}

int main() {
    std::printf("%d %d\n", Holder<Color>::size(), size_of(Red));
    std::vector<Color> v;
    v.push_back(Red);
    v.push_back(Green);
    std::printf("%d %d\n", (int)v.size(), (int)v[1]);
}
