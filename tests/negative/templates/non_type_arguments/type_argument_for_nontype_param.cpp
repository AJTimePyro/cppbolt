struct C {};

template<int N>
struct Box {};

// A bare class name is a type argument, not a value for the int parameter.
Box<C> b;

int main() {}
