struct S {
    int h() { return 3; }
    friend int f() { return h(); }
};
int main() { return f(); }
