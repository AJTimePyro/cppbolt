template <class T>
struct Box {
    int x;
};

Box<int> used;

template <>
struct Box<int> {
    int y;
};

int main() {}
