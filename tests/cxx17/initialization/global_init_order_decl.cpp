#include <cstdio>

int mark(char c) { return std::putchar(c); }
int a = mark('A');

int dependent(int* p) { return *p + mark('B'); }
int b = dependent(&a);

int c = mark('C');

int main() {}
