#include <cstdio>

int make() { return 42; }
template<class T> int value = make();
int dependent = value<int>;

struct Buffer {
    virtual char letter() { return '?'; }
};
struct Console : Buffer {
    char letter() override { return 'A'; }
};
struct Stream {
    Buffer* buffer;
    Stream(Buffer* target) : buffer(target) {}
    void write() { std::putchar(buffer->letter()); }
};
Console console;
Stream stream(&console);
struct Startup {
    Startup() { stream.write(); }
};
Startup startup;

int main() {
    std::printf(" %d %d\n", dependent, value<int>);
}
