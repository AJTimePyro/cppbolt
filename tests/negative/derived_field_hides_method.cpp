struct Base { int x() { return 1; } };
struct Derived : Base { int x; };

int main() {
    Derived d;
    return d.x();
}
