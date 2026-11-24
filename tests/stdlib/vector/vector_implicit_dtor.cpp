#include <cstdio>
#include <vector>

static int log[32];
static int n = 0;

struct Plain { int x; Plain(int v) : x(v) {} };
struct HasPlain { Plain p; HasPlain(int v) : p(v) {} ~HasPlain() { log[n++] = 10 + p.x; } };
struct Base { int b; Base(int v) : b(v) {} ~Base() { log[n++] = 20 + b; } };
struct Derived : Base { Plain p; Derived(int v) : Base(v), p(v) {} };

int main() {
  { std::vector<Plain> v; v.push_back(Plain(3)); }
  { std::vector<HasPlain> v; v.push_back(HasPlain(4)); }
  { std::vector<Derived> v; v.push_back(Derived(5)); }
  std::printf("n=%d log", n);
  for (int i = 0; i < n; ++i) std::printf(" %d", log[i]);
  std::printf("\n");
  return 0;
}
