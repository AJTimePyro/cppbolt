template <class T>
struct Box {
    T value;
    explicit Box(T v) : value(v) {}
};

template <class T>
explicit Box(T) -> Box<T*>;

int main() {
    Box b(1);
    (void)b;
}
