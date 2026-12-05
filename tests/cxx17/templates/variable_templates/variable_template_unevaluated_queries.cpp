template<class T> short value = T::missing;
static_assert(sizeof(value<int>) == sizeof(short));
static_assert(sizeof((value<int>)) == sizeof(short));
static_assert(noexcept(value<int>));
static_assert(noexcept(noexcept(value<int>)));
void helper() noexcept(noexcept(value<int>)) {}

int main() {
    return noexcept(value<int>) && noexcept(helper()) && sizeof(value<int>) == sizeof(short)
        && sizeof((value<int>)) == sizeof(short) ? 0 : 1;
}
