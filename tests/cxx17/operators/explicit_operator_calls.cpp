#include <cstdio>

struct Inner {
    int x;
};

struct Base {
    int bx;
    const int* operator->() const { return &bx; }
};

struct Derived : Base {
    int dy;
    const int* operator->() const { return &dy; }
};

struct Smart {
    Inner in;
    int arr[3];
    Inner* operator->() noexcept { return &in; }
    int& operator*() { return in.x; }
    int& operator[](int i) { return arr[i]; }
    int operator()(int a, int b) const { return a + b + in.x; }
    int operator+(int k) const { return in.x + k; }
    bool operator==(const Smart& o) const { return in.x == o.in.x; }
    operator int() const { return in.x * 2; }
    template <class T>
    T operator()(T v) const {
        return v + static_cast<T>(in.x);
    }
};

struct Vec2 {
    int x;
    int y;
};
Vec2 operator+(const Vec2& a, const Vec2& b) { return Vec2{a.x + b.x, a.y + b.y}; }

template <class T, class U>
T convert_it(const U& u) {
    return u.operator T();
}

int main() {
    Smart s{{10}, {1, 2, 3}};
    Smart s2{{10}, {0, 0, 0}};
    Inner* p = s.operator->();
    int& rx = s.operator*();
    rx = 11;
    int& r1 = s.operator[](1);
    r1 = 20;
    int c1 = s.operator()(3, 4);
    int c2 = s.operator+(5);
    bool eq = s.operator==(s2);
    int cv = s.operator int();
    int tmpl = s.template operator()<int>(8);
    int tmpl_conv = convert_it<int>(s);
    Vec2 v = operator+(Vec2{1, 2}, Vec2{3, 4});
    Derived d{{7}, 9};
    static_assert(noexcept(s.operator->()), "noexcept explicit operator->");
    decltype(s.operator->()) p2 = p;
    std::printf("%d %d %d %d %d %d %d %d %d %d %d %d\n",
                p2->x,
                s.arr[1],
                c1,
                c2,
                eq ? 1 : 0,
                cv,
                tmpl,
                tmpl_conv,
                v.x,
                v.y,
                *d.Base::operator->(),
                *d.operator->());
    return 0;
}
