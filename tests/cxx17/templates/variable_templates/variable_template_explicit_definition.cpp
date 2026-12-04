int count = 0;
int increment() { return ++count; }
namespace app {
template<class T = int> inline int value = increment();
template<class T> inline int value<T*> = increment();
template int value<>;
namespace nested { template<class T> int extra = increment(); }
template int nested::extra<int>;
}
template int app::value<long*>;
int main() { return count == 3 && app::value<int> > 0 ? 0 : 1; }
