#include <cstdio>

int g_val = 42;

template <class T>
struct Holder {
  T* buf;
  int* used;
  Holder(T* b, int* u) : buf(b), used(u) {}
  T* alloc(int n) {
    T* p = buf + *used;
    *used += n;
    return p;
  }
};

template <class T>
int read_global() {
  return g_val;
}

template <class T>
struct Base {
  virtual int get() const = 0;
};

template <class T>
struct Impl : Base<T> {
  int val;
  Impl(int v) : val(v) {}
  int get() const override { return val; }
};

int main() {
  int storage[8];
  int used = 0;
  Holder<int> h(storage, &used);
  int* p = h.alloc(3);
  *p = 10;

  int g_val = 999;
  int rg = read_global<int>();

  int val = -1;
  Impl<int> imp(77);
  Base<int>* bp = &imp;
  int vg = bp->get();

  (void)g_val;
  (void)val;
  std::printf("used=%d rg=%d vg=%d\n", used, rg, vg);
  return 0;
}
