#include <cstdio>
#include <memory>
#include <utility>

struct Widget {
    int v;
    Widget() : v(10) {}
    Widget(int a) : v(a) {}
    Widget(int a, int b) : v(a + b) {}
    Widget(const Widget& o) : v(o.v) {}
    Widget(Widget&& o) : v(o.v) { o.v = -1; }
    ~Widget() {}
};

struct MoveOnly {
    int v;
    explicit MoveOnly(int x) : v(x) {}
    MoveOnly(MoveOnly&& o) : v(o.v) { o.v = -1; }
    MoveOnly(const MoveOnly&) = delete;
};

struct Minimal {
    typedef char value_type;
    char* allocate(size_t n) { return static_cast<char*>(operator new(n)); }
    void deallocate(char* p, size_t) { operator delete(p); }
};

template <class T, class... Args>
void build(Args&&... args) {
    Minimal a;
    T* p = reinterpret_cast<T*>(a.allocate(sizeof(T)));
    std::allocator_traits<Minimal>::construct(a, p, static_cast<Args&&>(args)...);
    std::printf("%d\n", p->v);
    std::allocator_traits<Minimal>::destroy(a, p);
    a.deallocate(reinterpret_cast<char*>(p), sizeof(T));
}

int main() {
    build<Widget>();
    build<Widget>(1);
    Widget w(2);
    build<Widget>(w);
    build<Widget>(Widget(3));
    build<Widget>(4, 5);
    build<MoveOnly>(MoveOnly(6));
}
