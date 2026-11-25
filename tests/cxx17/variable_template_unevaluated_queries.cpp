template<class T> short value = T::missing;
static_assert(sizeof(value<int>) == sizeof(short));
static_assert(sizeof((value<int>)) == sizeof(short));

int main() {
    return noexcept(value<int>) && sizeof(value<int>) == sizeof(short)
        && sizeof((value<int>)) == sizeof(short) ? 0 : 1;
}
