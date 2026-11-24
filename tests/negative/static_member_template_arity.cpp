// Explicit template arguments do not change the number of function arguments.
struct Factory {
  template <class T> static int make(T x) { return (int)x; }
};
int main() { return Factory::make<int>(); }
