#include <iostream>

struct ostream {};

int main() {
    ::ostream local;
    std::ostream* stream = &local;
    return stream == nullptr;
}
