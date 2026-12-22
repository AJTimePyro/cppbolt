#include <cstdio>

namespace foo {
struct Q {
    typedef int bar;
};
struct Y {
    Q::bar f;
    Q::bar get() { return f; }
};
}

namespace outer {
namespace inner {
struct Q {
    using bar = int;
};
struct Y {
    Q::bar f;
};
}
}

namespace target {
struct Q {
    typedef int bar;
};
}
namespace user {
using namespace target;
struct Y {
    Q::bar f;
};
}

int main() {
    foo::Y y;
    y.f = 7;
    foo::Q::bar local = y.get();
    outer::inner::Y z;
    z.f = 8;
    user::Y u;
    u.f = 9;
    std::printf("%d %d %d %d\n", (int)sizeof(y.f), local, z.f, u.f);
}
