int main() {
    int* p = new (1, 2) int(3);
    return p != nullptr ? 0 : 1;
}
