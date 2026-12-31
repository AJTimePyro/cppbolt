template <class U>
struct DelBox {
    int v;
    DelBox() = delete;
    DelBox(int x) : v(x) {}
};

template <class T>
struct WrapDel {
    T first;
    WrapDel() : first() {}
};

int main() {
    WrapDel<DelBox<int>> wd;
    return wd.first.v;
}
