#include <exception>
#include <iostream>

struct Base {
    virtual ~Base() {}
};
struct Derived : Base {
    int x = 1;
};

int main() {
    try {
        Base b;
        Derived& d = dynamic_cast<Derived&>(b);
        (void)d;
    } catch (const std::exception& e) {
        std::cout << "bad_cast:" << e.what() << "\n";
    }
    try {
        int n = -1;
        int* p = new int[n];
        delete[] p;
    } catch (const std::exception& e) {
        std::cout << "bad_array_new_length:" << e.what() << "\n";
    }
    return 0;
}
