template <int* P = 0> struct BadDefault {};
BadDefault<> x;
int main() {}
