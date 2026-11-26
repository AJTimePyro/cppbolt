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

static_assert(through_local_pointer() == 5, "mutation through a local pointer");
static_assert(through_array_pointer() == 2, "pointer into a local array");

int main() {
    std::printf("%d %d\n", through_local_pointer(), through_array_pointer());
}
