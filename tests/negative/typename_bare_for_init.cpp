// Bare dependent type in a for-init declaration: clang++ requires
// 'typename' here.
template <class T>
void f() {
    for (T::char_type c = 0; c < 3; ++c) {
    }
}

struct S {
    using char_type = char;
};

int main() {
    f<S>();
}
