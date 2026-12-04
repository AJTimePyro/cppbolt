constexpr int f() {
    int a[2] = {1, 2};
    a[3] = 9;
    return a[3];
}
static_assert(f() == 9, "out-of-bounds assignment");
int main() {}
