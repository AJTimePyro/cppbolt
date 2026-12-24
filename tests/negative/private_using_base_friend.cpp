struct Derived;
struct Base {
    int x;
    friend int read(Derived&);
};
struct Derived : Base {
private:
    using Base::x;
};

int read(Derived& d) { return d.x; }
int main() {}
