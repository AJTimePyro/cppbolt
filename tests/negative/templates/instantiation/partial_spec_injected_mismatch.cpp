template <class T, class A>
struct Box {
  T val;
};

template <class A>
struct Box<bool, A> {
  Box* wrong_ptr() {
    Box<int, A>* p = nullptr;
    return p;
  }
};

int main() {
  Box<bool, int> b;
  return b.wrong_ptr() == nullptr ? 0 : 1;
}
