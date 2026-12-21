#include <iostream>

template <class T>
struct Node {
    T value;
    friend bool operator!=(const Node& a, const Node& b) { return a.value != b.value; }
};

template <class T>
struct Holder {
    // The operand type is the member template's own parameter, not the
    // class template's, so the call is only dependent because of `I`.
    template <class I>
    bool differ(I a, I b) {
        return a != b;
    }
};

int main() {
    Holder<int> h;
    std::cout << h.differ(Node<int>{1}, Node<int>{2}) << " "
              << h.differ(Node<int>{3}, Node<int>{3}) << std::endl;
    return 0;
}
