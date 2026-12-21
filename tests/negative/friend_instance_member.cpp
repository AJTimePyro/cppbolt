struct S {
    int n = 3;
    friend int f() { return n; }
};
int main() { return f(); }
