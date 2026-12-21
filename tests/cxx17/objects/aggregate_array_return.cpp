#include <cstdio>
struct Box {
    int value;
    Box(int n = 2) : value(n) { std::printf("+%d ", value); }
    Box(const Box&) = delete;
    ~Box() { std::printf("-%d ", value); }
};
struct Row { Box boxes[2]; int values[2] = {4, 5}; };
Row braced(int a, int b) { return Row{{Box(a), Box(b)}}; }
Row flat(int a) { return Row{Box{a}}; }
int main() {
    {
        auto r = braced(6, 7);
        std::printf("= %d %d %d %d ", r.boxes[0].value, r.boxes[1].value, r.values[0], r.values[1]);
    }
    {
        auto r = flat(8);
        std::printf("= %d %d ", r.boxes[0].value, r.boxes[1].value);
    }
    std::printf("end\n");
}
