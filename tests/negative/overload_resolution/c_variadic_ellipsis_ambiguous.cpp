int f(int x) { return x; }
char f(int x, ...) { return 0; }

int main() {
    return f(1);
}
