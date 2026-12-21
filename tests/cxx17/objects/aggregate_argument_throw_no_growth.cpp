#include <cstdio>

#ifdef __CPP_WASM__
extern "C" int __builtin_wasm_memory_size(int);
inline int current_pages() { return __builtin_wasm_memory_size(0); }
#else
inline int current_pages() { return 0; }
#endif

struct Box {
    int v;
    Box(int n) : v(n) {
        if (n == 2) throw 9;
    }
    ~Box() {}
};

struct Row {
    int pad[1024];
    Box a;
    Box b;
};

void sink(Row r) { (void)r; }

int main() {
    int before = current_pages();
    int caught = 0;
    for (int i = 0; i < 5000; i++) {
        try {
            sink(Row{{0}, Box(1), Box(2)});
        } catch (int) {
            caught++;
        }
    }
    int after = current_pages();
    std::printf("stable=%d caught=%d\n", after == before, caught);
    return 0;
}
