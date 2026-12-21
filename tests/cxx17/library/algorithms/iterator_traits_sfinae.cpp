#include <algorithm>
#include <cstdio>
#include <functional>
#include <iterator>
#include <memory>
#include <type_traits>
#include <vector>

#include <detail/type_traits/is_allocator.h>

struct NonCopyableLess {
    NonCopyableLess() {}
    NonCopyableLess(const NonCopyableLess&) = delete;
    NonCopyableLess& operator=(const NonCopyableLess&) = delete;
    bool operator()(int a, int b) const { return a < b; }
};

int main() {
    int failures = 0;

    // iterator_traits<int> must SFINAE away instead of hard-erroring.
    if (std::__has_input_iterator_category<int>::value) ++failures;
    if (!std::__has_input_iterator_category<int*>::value) ++failures;
    if (!std::__has_input_iterator_category<std::vector<int>::iterator>::value) ++failures;
    if (!std::is_same<std::__iterator_value_type<int*>, int>::value) ++failures;

    if (!std::__is_allocator_v<std::allocator<int>>) ++failures;
    if (std::__is_allocator_v<std::less<int>>) ++failures;

    // C++17 comparator typedefs on the non-transparent specializations.
    if (!std::is_same<std::less<int>::first_argument_type, int>::value) ++failures;
    if (!std::is_same<std::less<int>::second_argument_type, int>::value) ++failures;
    if (!std::is_same<std::less<int>::result_type, bool>::value) ++failures;
    if (!std::is_same<std::greater<int>::result_type, bool>::value) ++failures;
    if (!std::is_same<std::equal_to<int>::first_argument_type, int>::value) ++failures;
    if (!std::is_same<std::less<void>::is_transparent, void>::value) ++failures;
    if (!std::is_same<std::greater<void>::is_transparent, void>::value) ++failures;
    if (!std::is_same<std::equal_to<void>::is_transparent, void>::value) ++failures;

    int data[] = {5, 1, 4, 2, 3};
    std::vector<int> v(data, data + 5);
    std::make_heap(v.begin(), v.end(), NonCopyableLess());
    v.push_back(6);
    std::push_heap(v.begin(), v.end(), NonCopyableLess());
    std::pop_heap(v.begin(), v.end(), NonCopyableLess());
    if (v.back() != 6) ++failures;

    std::printf("iterator_traits_sfinae=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
