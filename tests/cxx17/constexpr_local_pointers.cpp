#include <cstdio>

constexpr int through_local_pointer() {
    int value = 1;
    int* pointer = &value;
    *pointer = 4;
    ++*pointer;
    return value;
}

constexpr int through_array_pointer() {
    int values[3] = {1, 2, 3};
    int* pointer = values + 1;
    return *pointer;
}

constexpr int through_pointer_increment() {
    int values[3] = {1, 2, 3};
    int* pointer = values;
    ++pointer;
    --pointer;
    ++pointer;
    return *pointer;
}

static_assert(through_local_pointer() == 5, "mutation through a local pointer");
static_assert(through_array_pointer() == 2, "pointer into a local array");
static_assert(through_pointer_increment() == 2, "pointer increment and decrement");

int main() {
    std::printf("%d %d %d\n", through_local_pointer(), through_array_pointer(),
                through_pointer_increment());
}
