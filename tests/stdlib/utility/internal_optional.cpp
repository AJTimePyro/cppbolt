#include <cstdio>
#include <detail/utility/optional.h>

// Mirrors polymorphic_allocator: constructible and copyable, not assignable.
struct Alloc {
    int id;
    Alloc(int i) : id(i) {}
    Alloc(const Alloc& o) : id(o.id) {}
    Alloc& operator=(const Alloc&) = delete;
};

int main() {
    std::__optional<Alloc> a;
    std::printf("empty=%d eq=%d ne=%d\n", (int)(bool)a, (int)(a == std::nullopt),
                (int)(a != std::nullopt));

    std::__optional<Alloc> b(Alloc(7));
    std::printf("b=%d id=%d arrow=%d\n", (int)(bool)b, (*b).id, b->id);

    std::__optional<Alloc> c(b);
    std::printf("c=%d id=%d\n", (int)(bool)c, c->id);
    const std::__optional<Alloc>& cb = b;
    std::printf("const=%d id=%d\n", (int)(bool)cb, cb->id);

    a = Alloc(3);
    std::printf("a=%d id=%d\n", (int)(bool)a, a->id);

    a = std::nullopt;
    std::printf("a=%d eq=%d\n", (int)(bool)a, (int)(a == std::nullopt));

    a.swap(b);
    std::printf("swap=%d %d\n", a->id, (int)(bool)b);

    std::__optional<Alloc> d;
    d = c;
    std::printf("d=%d id=%d\n", (int)(bool)d, d->id);

    std::__optional<Alloc> e;
    e = d;
    std::printf("e=%d id=%d\n", (int)(bool)e, e->id);
    return 0;
}
