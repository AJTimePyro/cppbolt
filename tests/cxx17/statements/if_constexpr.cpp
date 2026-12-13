#include <cstdio>

template <class T>
struct dependent {
    // The discarded branch is not instantiated for T = int.
    static int value() {
        if constexpr (sizeof(T) == sizeof(int)) {
            return 1;
        } else {
            return T::nonexistent;
        }
    }
};

int plain(int x) {
    if constexpr (true) {
        x += 1;
    } else {
        x += 100;
    }
    if constexpr (false) {
        x += 1000;
    }
    return x;
}

template <class T>
int chain(T) {
    if constexpr (sizeof(T) == 1) {
        return 1;
    } else if constexpr (sizeof(T) == 2) {
        return 2;
    } else {
        return 3;
    }
}

template <class T>
auto deduce(T x) {
    if constexpr (sizeof(T) == 4) {
        return x + 1;
    } else {
        return 0.5;
    }
}

int with_init() {
    if constexpr (int y = 2; sizeof(y) > 1) {
        return y;
    }
    return 0;
}

template <class T>
int no_return_needed(T) {
    if constexpr (sizeof(T) == 4) {
        return 7;
    }
    return 0;
}

int main() {
    std::printf("%d %d %d %d %d %d %d %d\n", plain(1), chain<char>('a'), chain<short>(0),
                chain<int>(0), deduce(3), with_init(), dependent<int>::value(),
                no_return_needed(1));
    return 0;
}
