#include <cstdio>

namespace outer {
namespace inner {
struct Base {
    virtual ~Base() {}
    virtual int f(const Base&) const noexcept = 0;
};
} // namespace inner
} // namespace outer

struct Derived : outer::inner::Base {
    int f(const outer::inner::Base&) const noexcept override { return 7; }
};

int main() {
    Derived d;
    outer::inner::Base& b = d;
    std::printf("%d\n", b.f(d));
    std::printf("%d\n", (int)(sizeof(outer::inner::Base*) == sizeof(void*)));
}
