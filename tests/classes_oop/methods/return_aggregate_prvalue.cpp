#include <iostream>
#include <string>

struct Point {
    int v;
    Point(int x) : v(x) {}
};

struct One {
    Point p;
};

struct Two {
    Point p;
    int n;
};

struct Text {
    int a;
    std::string s;
};

struct Bare {
    int x;
    int y;
};

One one() { return One{Point(11)}; }
Two two() { return Two{Point(22), 2}; }
Text text() { return Text{1, std::string("hi")}; }
Bare bare() { return {7, 8}; }

int main() {
    std::cout << one().p.v << " " << two().p.v << " " << two().n << " "
              << text().a << " " << text().s << " " << bare().x << " " << bare().y
              << std::endl;
    return 0;
}
