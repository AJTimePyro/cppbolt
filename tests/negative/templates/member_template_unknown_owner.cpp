struct SomeType {};

int main() {
    int x = 0;
    // A qualified name whose owner is a class, not an alias: no member `f`.
    SomeType::f<int*>(&x);
}
