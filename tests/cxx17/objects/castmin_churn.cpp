#include <cstdio>
#include <new>

template <class T>
struct P {
  T* p;
  P(T* q) : p(q) {}
  template <class U>
  P(const P<U>& o) : p(static_cast<T*>(o.p)) {}
  T* operator->() const { return p; }
};

struct Base { int x; };
struct Node : Base { int y; };

static P<Base> tobase(Node* n) { return P<Base>(n); }
static P<Node> tonode(Node* n) { return static_cast<P<Node>>(tobase(n)); }

int main() {
  Node n;
  n.x = 1;
  n.y = 2;
  P<Node> q = tonode(&n);
  // A double free of the 8-byte result buffer leaves a self-cycle in the
  // runtime free list; a larger request then never terminates.
  for (int i = 0; i < 64; ++i) {
    void* p = ::operator new(16);
    ::operator delete(p);
  }
  std::printf("x=%d y=%d\n", q->x, q->y);
  return 0;
}
