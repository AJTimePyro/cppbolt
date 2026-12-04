double value() { return 2.5; }
int main() {
    const double d = value();
    static_assert(d == 2.5, "runtime float initializer");
}
