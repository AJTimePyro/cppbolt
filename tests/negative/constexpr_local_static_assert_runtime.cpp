int value() { return 3; }
int check(int n) {
    static_assert(n == 3, "parameter is not a constant expression");
    return n;
}
int main() { return check(value()); }
