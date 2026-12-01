#include <cstdio>

namespace std {
namespace pmr {
struct Base {
    virtual ~Base() {}
    virtual int f(const Base&) const noexcept = 0;
};
} // namespace pmr
} // namespace std

struct Derived : std::pmr::Base {
    int f(const std::pmr::Base&) const noexcept override { return 7; }
};

int main() {
    Derived d;
    std::pmr::Base& b = d;
    std::printf("%d\n", b.f(d));
    std::printf("%d\n", (int)sizeof(std::pmr::Base*));
}
