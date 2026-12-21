int main() {
    int& r = const_cast<int&>(5);
    (void)r;
}
