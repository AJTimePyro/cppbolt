namespace origin { template<class T> int value = 1; }
namespace elsewhere { template int origin::value<int>; }
int main() {}
