template<class T> int invalid_initializer = T::missing;
template<class T> T specialized = T::missing;
template<class T> T specialized<T*> = T::missing;
template<class T> auto inferred = (T)7;

using Declared = decltype(invalid_initializer<int>);
using Lvalue = decltype((invalid_initializer<int>));
using Partial = decltype(specialized<int*>);
using Inferred = decltype(inferred<short>);

int kind(int*) { return 1; }
int kind(short*) { return 2; }

int main() {
    Declared* declared = nullptr;
    Partial* partial = nullptr;
    Inferred* inferred = nullptr;
    int storage = 0;
    Lvalue alias = storage;
    alias = 7;
    return kind(declared) == 1 && kind(partial) == 1 && kind(inferred) == 2
        && storage == 7 ? 0 : 1;
}
