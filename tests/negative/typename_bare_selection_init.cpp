// Bare dependent type in a selection-init declaration: clang++
// requires 'typename' here.
template <class T>
int f() {
    if (T::char_type x = 5) return x;
    return 0;
}

struct S {
    using char_type = char;
};

int main() { return f<S>(); }
