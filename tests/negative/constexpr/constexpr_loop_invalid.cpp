constexpr int bad() {
    int s = 0;
    for (int i = 0; i < 3; ++i) s += (1 / i);
    return s;
}
static_assert(bad() == 0, "division by zero in an evaluated iteration");
int main() {}
