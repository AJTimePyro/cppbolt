#include <exception>
#include <iostream>
#include <stdexcept>
#include <string>

namespace app {
struct Base {
    virtual ~Base() {}
    virtual const char* label() const noexcept { return "base"; }
};

struct Derived : Base {
    const char* msg;
    explicit Derived(const char* s) : msg(s) {}
    template <class T>
    explicit Derived(const T& s, int) : msg(s) {}
    const char* label() const noexcept override { return msg; }
};
} // namespace app

int main() {
    std::logic_error l1("log1");
    std::logic_error l2(std::string("log2"));
    std::runtime_error r1("run1");
    std::runtime_error r2(std::string("run2"));

    std::exception& el1 = l1;
    std::exception& el2 = l2;
    std::exception& er1 = r1;
    std::exception& er2 = r2;

    std::logic_error lc(l1);
    std::runtime_error rc(r2);

    std::cout << "l1:" << l1.what() << "\n";
    std::cout << "l2:" << l2.what() << "\n";
    std::cout << "r1:" << r1.what() << "\n";
    std::cout << "r2:" << r2.what() << "\n";
    std::cout << "el1:" << el1.what() << "\n";
    std::cout << "el2:" << el2.what() << "\n";
    std::cout << "er1:" << er1.what() << "\n";
    std::cout << "er2:" << er2.what() << "\n";
    std::cout << "lc:" << lc.what() << "\n";
    std::cout << "rc:" << rc.what() << "\n";

    try {
        throw std::runtime_error("thrown");
    } catch (const std::exception& e) {
        std::cout << "caught:" << e.what() << "\n";
    }

    app::Derived d1("app1");
    app::Derived d2("app2", 0);
    app::Base& bd1 = d1;
    app::Base& bd2 = d2;
    std::cout << "d1:" << bd1.label() << "\n";
    std::cout << "d2:" << bd2.label() << "\n";
    return 0;
}
