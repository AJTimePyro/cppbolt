#include <cstdio>
#include <initializer_list>
#include <vector>

struct Example {
    int tag;
    Example(int, int) : tag(1) {}
    Example(std::initializer_list<int>) : tag(2) {}
};

int main() {
    std::allocator<int> ai;
    std::allocator<bool> ab;
    std::vector<int> a({1, 2, 3}, ai);
    std::vector<bool> b({true, false, true}, ab);
    std::printf("vectors=%d%d%d%d%d%d\n", (int)a.size(), a[0], a[2], (int)b.size(),
                (int)b[0], (int)b[2]);

    Example paren(1, 2);
    Example braced{1, 2};
    Example empty{};
    std::printf("example=%d%d%d\n", paren.tag, braced.tag, empty.tag);

    a = {7, 8, 9};
    a.insert(a.begin(), {4, 5});
    std::printf("modified=%d%d%d\n", (int)a.size(), a[0], a[4]);
}
