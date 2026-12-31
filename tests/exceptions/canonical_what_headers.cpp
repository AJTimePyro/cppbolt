#include <exception>
#include <iostream>
#include <new>
#include <typeinfo>

struct Base {
    virtual ~Base() {}
};
struct Derived : Base {
    int x = 1;
};
struct Custom : std::exception {
    const char* what() const noexcept override { return "custom"; }
};

int main() {
    std::bad_alloc ba;
    std::bad_array_new_length banl;
    std::bad_cast bc;
    std::bad_typeid bt;
    Custom c;
    std::cout << "ba:" << ba.what() << "\n";
    std::cout << "banl:" << banl.what() << "\n";
    std::cout << "bc:" << bc.what() << "\n";
    std::cout << "bt:" << bt.what() << "\n";
    std::cout << "custom:" << c.what() << "\n";
    try {
        Base b;
        Derived& d = dynamic_cast<Derived&>(b);
        (void)d;
    } catch (const std::exception& e) {
        std::cout << "caught_bc:" << e.what() << "\n";
    }
    return 0;
}
