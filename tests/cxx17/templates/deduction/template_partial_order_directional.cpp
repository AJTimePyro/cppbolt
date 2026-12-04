template<class A, class B> struct Select;
template<class T, class U> struct Select<T*, U> { static constexpr int value = 1; };
template<class T, class U> struct Select<T, U**> { static constexpr int value = 2; };
template<class T, class U> struct Select<T*, U**> { static constexpr int value = 3; };

template<class A, class B> struct Repeated;
template<class A, class B> struct Repeated<A*, B*> { static constexpr int value = 1; };
template<class T> struct Repeated<T*, T*> { static constexpr int value = 2; };

static_assert(Select<int*, int>::value == 1);
static_assert(Select<int, int**>::value == 2);
static_assert(Select<int*, int**>::value == 3);
static_assert(Repeated<int*, long*>::value == 1);
static_assert(Repeated<int*, int*>::value == 2);

int main() { return 0; }
