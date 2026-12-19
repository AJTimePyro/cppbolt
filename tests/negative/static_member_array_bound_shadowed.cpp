struct A {
    static const int n = 3;
    int f(int n) { int a[n]; return sizeof(a); }
};
int main() { return A{}.f(2); }
