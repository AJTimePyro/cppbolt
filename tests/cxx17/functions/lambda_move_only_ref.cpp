#include <algorithm>
#include <cstdio>
#include <memory>
#include <vector>

int main() {
    std::vector<std::unique_ptr<int>> v;
    v.push_back(std::make_unique<int>(3));
    v.push_back(std::make_unique<int>(10));
    v.push_back(std::make_unique<int>(5));
    auto cmp = [](const std::unique_ptr<int>& a, const std::unique_ptr<int>& b) {
        return *a < *b;
    };
    std::make_heap(v.begin(), v.end(), cmp);
    int top1 = *v.front();
    std::pop_heap(v.begin(), v.end(), cmp);
    v.pop_back();
    int top2 = *v.front();
    std::printf("%d %d\n", top1, top2);
    return (top1 == 10 && top2 == 5) ? 0 : 1;
}
