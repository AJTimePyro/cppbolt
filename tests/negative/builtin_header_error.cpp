// The diagnostic must name the built-in header and the line inside it,
// not the file that included it.
#include <type_traits>
#include <vector>

struct BadAlloc {
    typedef int value_type;
    typedef size_t size_type;
    typedef ptrdiff_t difference_type;
    typedef int* pointer;
    typedef const int* const_pointer;
    typedef int& reference;
    typedef const int& const_reference;
    typedef std::false_type propagate_on_container_move_assignment;
    typedef std::false_type propagate_on_container_copy_assignment;
    typedef std::false_type propagate_on_container_swap;
    typedef std::false_type is_always_equal;
private:
    pointer allocate(size_type);
    void deallocate(pointer, size_type);
    size_type max_size() const;
};

int main() {
    std::vector<int, BadAlloc> v;
    v.push_back(1);
    return 0;
}
