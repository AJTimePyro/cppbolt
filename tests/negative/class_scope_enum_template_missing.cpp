template <class T>
struct S {
    enum E { A = 1, B = 5 };
};

int main() {
    int x = S<int>::Missing;
    (void)x;
    return 0;
}
