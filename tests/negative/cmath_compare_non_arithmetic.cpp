#include <cmath>

struct Weird {};
bool operator>(Weird, Weird) { return true; }

int main() {
    return (int)std::isgreater(Weird(), Weird());
}
