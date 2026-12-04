constexpr int values[3] = {1, 2, 3};
static_assert(*(values + 3) == 0, "one past the end cannot be dereferenced");
int main() {}
