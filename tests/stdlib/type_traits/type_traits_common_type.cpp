#include <cstdio>
#include <type_traits>

template <class T, class U>
void check(const char* label) {
    std::printf("%s=%d\n", label, (int)std::is_same<T, U>::value);
}

int main() {
    check<std::common_type<int, int>::type, int>("int,int");
    check<std::common_type<int, double>::type, double>("int,double");
    check<std::common_type<int, unsigned>::type, unsigned>("int,unsigned");
    check<std::common_type<char, int>::type, int>("char,int");
    check<std::common_type<int&, const int&>::type, int>("refs");
    check<std::common_type<void, void>::type, void>("void,void");
    check<std::common_type<int[3], int[3]>::type, int*>("arrays");
    check<std::common_type_t<int, double>, double>("alias");
}
