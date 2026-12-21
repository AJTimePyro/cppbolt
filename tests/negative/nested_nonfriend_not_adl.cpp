struct Outer {
    struct Inner {
        static int helper(Inner) { return 1; }
    };
};

int main() {
    Outer::Inner i;
    return helper(i);
}
