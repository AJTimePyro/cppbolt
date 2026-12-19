int value = 7;
struct Record {};
template<class T> struct Wrapper {
    T value;
    int get() const { return value; }
};
int main() { return Wrapper<Record>{}.get(); }
