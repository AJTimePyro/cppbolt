template <class T>
struct MustBeLarge {
    static_assert(sizeof(T) >= 8, "type too small");
};

int main() {
    MustBeLarge<char> m;
    (void)m;
    return 0;
}
