#include <iostream>
#include <type_traits>
#include <utility>
#include <vector>
#include <detail/iterator.h>

int main() {
    typedef std::pair<const int, long> value_type;
    typedef value_type* iterator;
    std::cout << std::is_same<std::__iter_key_type<iterator>, int>::value << " "
              << std::is_same<std::__iter_mapped_type<iterator>, long>::value << " "
              << std::is_same<std::__iter_to_alloc_type<iterator>,
                              std::pair<int, long>>::value
              << std::endl;
    return 0;
}
