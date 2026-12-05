#include <cstdio>
namespace ns {
struct S { virtual ~S() {} int v; S():v(7){} };
static S inst;
inline S* get() { return &inst; }
static S* ptr = &inst;
}
int main() {
    std::printf("%d %d\n", ns::get()->v, ns::ptr->v);
    return 0;
}
