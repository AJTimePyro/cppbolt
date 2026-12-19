struct M {
    M() {}
    M(const M&) = delete;
    M(M&&) {}
};

int main() {
    M m;
    M n = static_cast<M>(m);
    (void)n;
    return 0;
}
