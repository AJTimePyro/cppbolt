#include <cstdio>
#include <type_traits>

template <class _Tp, class _Up, class = void>
struct has_rebind : std::false_type {};
template <class _Tp, class _Up>
struct has_rebind<_Tp, _Up, std::void_t<typename _Tp::template rebind<_Up>>> : std::true_type {};

template <class _Tp, class _Up, bool = has_rebind<_Tp, _Up>::value>
struct ptr_rebind {
  typedef typename _Tp::template rebind<_Up> type;
};
template <template <class, class...> class _Sp, class _Tp, class... _Args, class _Up>
struct ptr_rebind<_Sp<_Tp, _Args...>, _Up, false> {
  typedef _Sp<_Up, _Args...> type;
};

template <class _Tp, class _Up, class = void>
struct has_rebind_other : std::false_type {};
template <class _Tp, class _Up>
struct has_rebind_other<_Tp, _Up, std::void_t<typename _Tp::template rebind<_Up>::other>>
    : std::true_type {};

template <class _Tp, class _Up, bool = has_rebind_other<_Tp, _Up>::value>
struct alloc_rebind {
  typedef typename _Tp::template rebind<_Up>::other type;
};
template <template <class, class...> class _Alloc, class _Tp, class... _Args, class _Up>
struct alloc_rebind<_Alloc<_Tp, _Args...>, _Up, false> {
  typedef _Alloc<_Up, _Args...> type;
};

template <class T>
struct CustomAlloc {
  template <class U>
  struct rebind {
    typedef CustomAlloc<U> other;
  };
};
template <class T>
struct FallbackAlloc {
  typedef T value_type;
};
struct NonTmplAlloc {
  typedef int value_type;
  template <class U>
  struct rebind {
    typedef CustomAlloc<U> other;
  };
};

template <class T>
struct SimpleFancy {
  T* p;
};
template <class T>
struct CustomFancy {
  typedef T element_type;
  template <class U>
  using rebind = CustomFancy<U>;
  T* p;
};
template <class T>
struct CustomFancyBox {
  template <class U>
  using rebind = CustomFancy<U>;
};

int main() {
  using A1 = typename alloc_rebind<CustomAlloc<int>, double>::type;
  using A2 = typename alloc_rebind<FallbackAlloc<int>, double>::type;
  using A3 = typename alloc_rebind<NonTmplAlloc, double>::type;
  using R1 = typename ptr_rebind<SimpleFancy<int>, double>::type;
  using R2 = typename ptr_rebind<CustomFancy<int>, double>::type;
  using R3 = typename ptr_rebind<CustomFancyBox<int>, double>::type;
  std::printf("a=%d%d%d r=%d%d%d\n",
              (int)std::is_same<A1, CustomAlloc<double>>::value,
              (int)std::is_same<A2, FallbackAlloc<double>>::value,
              (int)std::is_same<A3, CustomAlloc<double>>::value,
              (int)std::is_same<R1, SimpleFancy<double>>::value,
              (int)std::is_same<R2, CustomFancy<double>>::value,
              (int)std::is_same<R3, CustomFancy<double>>::value);
  return 0;
}
