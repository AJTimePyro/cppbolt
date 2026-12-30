// Bare dependent type in a local declaration: clang++ requires
// 'typename' here.
template <class T>
void f() {
    T::char_type x;
    (void)x;
}

struct S {
    using char_type = char;
};

int main() {
    f<S>();
}
