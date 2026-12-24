#include <cstdio>
#include <type_traits>

template <class T, class U>
void check(const char* label) {
    std::printf("%s=%d\n", label, (int)std::is_same<T, U>::value);
}

template <class T, class = void>
struct has_type {
    static const bool value = false;
};
template <class T>
struct has_type<T, std::void_t<typename T::type> > {
    static const bool value = true;
};

int main() {
    check<std::common_type<int, int>::type, int>("int,int");
    check<std::common_type<int, double>::type, double>("int,double");
    check<std::common_type<int, unsigned>::type, unsigned>("int,unsigned");
    check<std::common_type<char, int>::type, int>("char,int");
    check<std::common_type<int&, const int&>::type, int>("refs");
    check<std::common_type<void, void>::type, void>("void,void");
    check<std::common_type<int[3], int[3]>::type, int*>("arrays");
    check<std::common_type_t<int, double>, double>("alias");
    check<std::common_type<int>::type, int>("one-arg");
    check<std::common_type<int&>::type, int>("one-arg-ref");
    check<std::common_type<int, double, char>::type, double>("fold");
    std::printf("void-mixed=%d,%d\n", (int)has_type<std::common_type<int, void> >::value,
                (int)has_type<std::common_type<void, int> >::value);
    check<std::common_type<void>::type, void>("void-one");
}
