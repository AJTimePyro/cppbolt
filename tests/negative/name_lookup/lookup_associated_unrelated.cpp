namespace NS { struct X {}; }
template <class T> int call(T value) { return pick(value); }
int pick(NS::X) { return 1; }
int main() { return call(NS::X{}); }
