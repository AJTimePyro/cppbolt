template <class T>
int value = 1;

template <>
int value<int> = 7;

template <class T>
struct Box {
    int v = 1;
};

template <>
struct Box<int> {
    int v = 42;
};

int read_spec() {
    return value<int>;
}

int main() {
    Box<int> box;
    return read_spec() + box.v - 49;
}
