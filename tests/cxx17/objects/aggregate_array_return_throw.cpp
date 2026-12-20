#include <cstdio>

struct Box {
    int value;
    Box(int n) : value(n) {
        std::printf("+%d ", value);
        if (value == 2) throw 99;
    }
    Box(const Box&) = delete;
    ~Box() { std::printf("-%d ", value); }
};

struct Row {
    Box boxes[2];
};

Row make_prvalue_throw() {
    return Row{{Box(1), Box(2)}};
}

Row make_convert_throw() {
    return Row{{10, 2}};
}

Row make_ok() {
    return Row{{Box(5), Box(6)}};
}

void sink(Row r) {
    std::printf("sink=%d ", r.boxes[0].value);
}

int main() {
    {
        auto r = make_ok();
        std::printf("ok=%d,%d ", r.boxes[0].value, r.boxes[1].value);
    }
    try {
        auto r = make_prvalue_throw();
    } catch (int e) {
        std::printf("c1=%d ", e);
    }
    try {
        auto r = make_convert_throw();
    } catch (int e) {
        std::printf("c2=%d ", e);
    }
    try {
        sink(Row{{Box(3), Box(2)}});
    } catch (int e) {
        std::printf("c3=%d ", e);
    }
    std::printf("end\n");
    return 0;
}
