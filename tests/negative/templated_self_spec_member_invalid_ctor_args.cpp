template <class U>
struct Box {
    U v;
    Box(U x) : v(x) {}
    Box(const Box&) = default;
};

template <class T>
struct Wrap {
    T first;
    Wrap(const char* s) : first(s) {}
};

int main() {
    Wrap<Box<int>> w("oops");
    return w.first.v;
}
