struct Value {
    Value() = default;
    explicit Value(const Value&) {}
};

int main() {
    Value source;
    Value copy = source;
}
