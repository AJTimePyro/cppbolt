#include <iostream>
#include <type_traits>
#include <utility>

int main() {
    typedef std::pair<const int, long> P;
    P p(1, 2L);
    std::cout << std::is_same<P::first_type, const int>::value << " "
              << std::is_same<P::second_type, long>::value << " " << p.first << " " << p.second
              << std::endl;
    return 0;
}
