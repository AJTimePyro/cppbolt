int runtime_value() { return 1; }
constexpr int f(bool b) {
    if (b && runtime_value()) return 1;
    return 0;
}
static_assert(f(true) == 0);
int main() {}
