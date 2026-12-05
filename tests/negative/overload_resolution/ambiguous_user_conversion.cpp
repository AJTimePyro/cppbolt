struct P {
    int v;
    operator bool() const { return v != 0; }
    operator char() const { return static_cast<char>(v); }
};

int main() {
    P p = {2};
    (void)(int)p;
}
