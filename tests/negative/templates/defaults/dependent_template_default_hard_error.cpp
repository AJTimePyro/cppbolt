template<class T> struct Bad {
    using Missing = typename T::missing;
    static constexpr int value = 1;
};
template<class T, int N = Bad<T>::value> int probe(T, int);
template<class T> int probe(T, long) { return 0; }
int main() { return probe(0, 0); }
