#include <cstdio>

namespace NS {
    struct Data { int value; void touch() {} };
    int pickValue(int Data::*) { return 1; }
    int pickTouch(void (Data::*)()) { return 2; }
    template <class T> struct Box {};
    int pickBox(NS::Box<int>) { return 3; }
}

struct Outer {
    struct Inner {};
    friend int pickNested(Inner) { return 4; }
};
struct Outer2 { struct Inner2 {}; };
struct Global {};

template <class T> int callValue(T value) { return pickValue(value); }
template <class T> int callTouch(T value) { return pickTouch(value); }
template <class T> int callBox(T value) { return pickBox(value); }
template <class T> int callNested(T value) { return pickNested(value); }
template <class T> int callGlobal(T value) { return pickGlobal(value); }

int pickGlobal(Outer2::Inner2) { return 5; }
int pickGlobal(Global) { return 6; }

int main() {
    std::printf("assoc=%d%d%d%d%d%d\n",
                callValue(&NS::Data::value),
                callTouch(&NS::Data::touch),
                callBox(NS::Box<int>{}),
                callNested(Outer::Inner{}),
                callGlobal(Outer2::Inner2{}),
                callGlobal(Global{}));
    return 0;
}
