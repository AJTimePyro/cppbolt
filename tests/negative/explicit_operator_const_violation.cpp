struct MutOnly {
    int x;
    int* operator->() { return &x; }
};

int main() {
    const MutOnly m{5};
    return *m.operator->();
}
