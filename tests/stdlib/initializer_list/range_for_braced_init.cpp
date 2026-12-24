#include <cstdio>
#include <initializer_list>

int main() {
    int sum = 0;
    for (int n : {3, 6}) sum += n;
    std::printf("sum=%d\n", sum);

    int prod = 1;
    for (auto n : {2, 3, 4}) prod *= n;
    std::printf("prod=%d\n", prod);

    int one = 0;
    for (int n : {7}) one += n;
    std::printf("one=%d\n", one);
}
