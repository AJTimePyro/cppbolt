template<class T, class U> struct Owner {
    template<class V> static constexpr int value = 0;
};
template<class T, class U> template<class V>
constexpr int Owner<U, T>::value<V*> = 1;
int main() {}
