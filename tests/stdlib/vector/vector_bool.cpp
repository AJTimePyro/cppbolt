#include <cstdio>
#include <type_traits>
#include <vector>

int main() {
  std::vector<bool> v{true, false, true, false};
  std::printf("proxy=%d iter=%d size=%d\n",
              (int)std::is_same<std::vector<bool>::reference, bool&>::value,
              (int)std::is_same<std::vector<bool>::iterator, bool*>::value,
              (int)v.size());
  bool b0 = v[0];
  bool b1 = v[1];
  if (v[2]) std::printf("condition ");
  v[1] = true;
  std::vector<bool>::reference r = v[3];
  r = true;
  std::printf("b0=%d b1=%d b3=%d\n", (int)b0, (int)b1, (int)(bool)v[3]);

  v.push_back(true);
  v.insert(v.begin() + 1, false);
  v.erase(v.begin() + 2);
  v.resize(3, false);
  std::printf("size=%d", (int)v.size());
  for (std::vector<bool>::const_iterator i = v.begin(); i != v.end(); ++i)
    std::printf(" %d", (int)*i);
  std::printf("\n");
  int seen = 0;
  for (std::vector<bool>::reverse_iterator i = v.rbegin(); i != v.rend(); ++i)
    seen = seen * 2 + (int)(bool)*i;
  std::printf("reverse=%d\n", seen);

  std::vector<bool> w(4, true);
  std::printf("other=%d %d\n", (int)w.size(), (int)(bool)w[0]);
  return 0;
}
