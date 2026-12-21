#include <cstdio>

struct A {
private:
    int x;
public:
    A() : x(1) {}
    int get() const { return x; }
    friend struct B;
    friend void bump(A&);
    template <class T>
    friend struct AllT;
};

struct B {
    void f(A& a) { a.x = 2; }
};

void bump(A& a) { a.x = 3; }

template <class T>
struct AllT {
    void f(A& a) { a.x = 4; }
};

template <class T>
struct Holder;

template <class T>
struct Node {
private:
    int v;
public:
    Node() : v(5) {}
    template <class>
    friend struct Holder;
};

template <class T>
struct Holder {
    int read(Node<T>& n) { return n.v; }
};

template <class D>
struct Base {
    int read(D& d) { return d.secret; }
};

template <class T>
struct Derived : Base<Derived<T>> {
private:
    int secret;
    friend struct Base<Derived<T>>;
public:
    Derived() : secret(6) {}
    int peek() { return this->read(*this); }
};

int main() {
    A a;
    B b;
    b.f(a);
    bump(a);
    AllT<int> t;
    t.f(a);
    Node<int> n;
    Holder<int> h;
    Derived<int> d;
    std::printf("%d %d %d\n", a.get(), h.read(n), d.peek());
    return 0;
}
