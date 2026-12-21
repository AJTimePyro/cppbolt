#include <cstdio>
#include <memory>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

int main() {
  int failures = 0;
  typedef std::pair<const int, long> PC;
  std::vector<PC> v;
  v.push_back(PC(1, 2L));
  v.push_back(PC(3, 4L));
  std::allocator<PC> alloc;
  std::hash<long long> hash;
  std::equal_to<int> equal;

  std::unordered_map m1(v.begin(), v.end());
  std::unordered_map m2(v.begin(), v.end(), 42);
  std::unordered_map m3(v.begin(), v.end(), 42, hash);
  std::unordered_map m4(v.begin(), v.end(), 42, hash, equal);
  std::unordered_map m5(v.begin(), v.end(), 42, hash, equal, alloc);
  std::unordered_map m6(v.begin(), v.end(), 42, alloc);
  std::unordered_map m7(v.begin(), v.end(), 42, hash, alloc);
  std::unordered_map m8(m1);
  typedef decltype(m1) M1_t;
  typedef decltype(m2) M2_t;
  typedef decltype(m3) M3_t;
  typedef decltype(m4) M4_t;
  typedef decltype(m5) M5_t;
  typedef decltype(m6) M6_t;
  typedef decltype(m7) M7_t;
  typedef decltype(m8) M8_t;

  if (!std::is_same<M1_t::key_type, int>::value) ++failures;
  if (!std::is_same<M1_t::mapped_type, long>::value) ++failures;
  if (!std::is_same<M2_t::hasher, std::hash<int> >::value) ++failures;
  if (!std::is_same<M3_t::hasher, std::hash<long long> >::value) ++failures;
  if (!std::is_same<M4_t::key_equal, std::equal_to<int> >::value) ++failures;
  if (!std::is_same<M5_t::allocator_type, std::allocator<PC> >::value) ++failures;
  if (!std::is_same<M6_t::allocator_type, std::allocator<PC> >::value) ++failures;
  if (!std::is_same<M7_t::hasher, std::hash<long long> >::value) ++failures;
  if (!std::is_same<decltype(m8), decltype(m1)>::value) ++failures;

  if (m1.size() != 2 || m1.at(3) != 4L) ++failures;
  if (m5.size() != 2 || m5.at(1) != 2L) ++failures;
  if (m8.size() != 2 || m8.at(1) != 2L) ++failures;

  std::printf("unordered_map_ctad=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
