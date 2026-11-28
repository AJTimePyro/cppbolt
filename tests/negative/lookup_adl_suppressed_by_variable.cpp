namespace N { struct X {}; int g(X) { return 1; } }
template <class T> int call(T value) {
    int g = 0;
    (void)g;
    return g(value);
}
int main() { return call(N::X{}); }
