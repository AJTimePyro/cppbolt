#include <cstdio>

struct Base {
    int value;
    int get() const { return value; }
};

struct Derived : Base {
private:
    using Base::value;
protected:
    using Base::get;
public:
    int initialize() {
        this->value = 7;
        return this->get();
    }
    friend int read(const Derived&);
};

int read(const Derived& d) {
    return d.value + d.get();
}

int main() {
    Derived d;
    const int initialized = d.initialize();
    std::printf("%d %d\n", initialized, read(d));
}
