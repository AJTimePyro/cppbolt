struct S {
    friend S* f() { return this; }
};
int main() { return 0; }
