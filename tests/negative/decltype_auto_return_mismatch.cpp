decltype(auto) f(bool b, const int& x) {
    if (b) return x;
    return 1;
}

int main() { int v = 0; return (int)f(false, v); }
