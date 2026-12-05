#include <cstdio>
#include <initializer_list>
#include <vector>

static void print_bits(std::vector<bool>& v) {
    for (size_t i = 0; i < v.size(); ++i)
        std::printf("%d", v[i] ? 1 : 0);
    std::printf("\n");
}

int main() {
    std::vector<bool> e;
    e.reserve(100);
    e.shrink_to_fit();
    std::printf("empty=%d\n", (int)e.capacity());
    std::vector<bool> z(5);
    std::printf("sized=%d%d%d\n", (int)z.size(), (int)z[0], (int)z[4]);
    std::vector<bool> ia(std::initializer_list<bool>{true, false, true}, std::allocator<bool>());
    std::printf("ilalloc=%d%d%d\n", (int)ia.size(), (int)ia[0], (int)ia[2]);

    std::vector<bool> src{true, false, true};
    std::vector<bool> moved(static_cast<std::vector<bool>&&>(src), std::allocator<bool>());
    std::printf("movealloc=%d%d\n", (int)moved.size(), (int)src.size());

    std::vector<bool> v{true, false, true, false};
    v.flip();
    print_bits(v);
    v[0].flip();
    print_bits(v);
    swap(v[0], v[2]);
    print_bits(v);
    v.emplace_back(1);
    v.emplace(v.begin(), 0);
    print_bits(v);

    std::vector<bool>::iterator i = v.begin();
    std::vector<bool>::const_iterator ci = v.cbegin();
    std::printf("mixed=%d%d%d\n", (int)(i == ci), (int)(ci == i), (int)(i + 1 == ci + 1));
    std::vector<bool>::reverse_iterator r = v.rbegin();
    std::printf("rev=%d%d%d\n", (int)r[1], (int)*(r + 2), (int)(r < v.rend()));

    int values[3] = {1, 1, 0};
    std::vector<bool>::iterator at = v.insert(v.begin() + 1, values, values + 3);
    std::printf("range=%d%d\n", (int)v.size(), (int)(at - v.begin()));


}
