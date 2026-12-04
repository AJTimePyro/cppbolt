#include <cstdio>

int process(int value) { return value + 10; }
int overloaded(int v) { return v + 1; }
int overloaded(int v, int w) { return v + w + 10; }

namespace ns { int overloaded(int v) { return v + 200; } }

struct Example {
    static int process(int value, int extra) { return value + extra; }
    static int overloaded(int v) { return v + 100; }
    static int execute() { return ::process(5); }
    static int pick() { return ::overloaded(3); }
    static int namespaced() { return ::overloaded(2) + ns::overloaded(2); }
};

int main() {
    std::printf("a=%d b=%d c=%d\n", Example::execute(), Example::pick(), Example::namespaced());
}
