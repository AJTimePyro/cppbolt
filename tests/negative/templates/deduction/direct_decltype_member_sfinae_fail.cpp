template <class T>
T&& my_declval() noexcept;

struct Only {
    template <class U>
    static decltype(my_declval<U&>().allocate(1), int()) test(int);
};

struct Missing {};

int main() {
    return sizeof(Only::test<Missing>(0));
}
