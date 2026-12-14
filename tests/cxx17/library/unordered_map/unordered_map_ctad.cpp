#include <cstdio>
#include <memory>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

int main() {
  int failures = 0;
  typedef std::pair<const int, long> value_type;
  typedef std::allocator<value_type> alloc_type;
  std::vector<value_type> v;
  v.push_back(value_type(1, 2L));
  v.push_back(value_type(3, 4L));
  alloc_type alloc;
  std::hash<int> hash;
  std::equal_to<int> equal;

  std::unordered_map m1(v.begin(), v.end());
  std::unordered_map m2(v.begin(), v.end(), 42);
  std::unordered_map m3(v.begin(), v.end(), 42, alloc);
  std::unordered_map m4(v.begin(), v.end(), 42, hash, equal, alloc);
  std::unordered_map m5({value_type(1, 2L)});
  std::unordered_map m6({value_type(1, 2L)}, 42, alloc);
  std::unordered_map m7({value_type(1, 2L)}, 42, hash, alloc);
  std::unordered_map m8(m1);

  typedef std::unordered_map<int, long, std::hash<int>, std::equal_to<int>,
                             std::allocator<std::pair<const int, long> > > expected;
  // The range guide's allocator default is the allocator of the iterator's
  // pair type, not of the container's const key.
  typedef std::unordered_map<int, long, std::hash<int>, std::equal_to<int>,
                             std::allocator<std::pair<int, long> > > deduced_alloc;
  if (!std::is_same<decltype(m1), deduced_alloc>::value) ++failures;
  if (!std::is_same<decltype(m2), deduced_alloc>::value) ++failures;
  if (!std::is_same<decltype(m3), expected>::value) ++failures;
  if (!std::is_same<decltype(m4), expected>::value) ++failures;
  if (!std::is_same<decltype(m5), expected>::value) ++failures;
  if (!std::is_same<decltype(m6), expected>::value) ++failures;
  if (!std::is_same<decltype(m7), expected>::value) ++failures;
  if (!std::is_same<decltype(m8), deduced_alloc>::value) ++failures;

  if (m1.size() != 2 || m1.at(3) != 4L) ++failures;
  if (m5.size() != 1 || m5.at(1) != 2L) ++failures;
  if (m8.size() != 2 || m8.at(1) != 2L) ++failures;

  std::printf("unordered_map_ctad=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
