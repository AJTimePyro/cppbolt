int main() {
    int* p = __builtin_addressof(42);
    return p != nullptr ? 0 : 1;
}
