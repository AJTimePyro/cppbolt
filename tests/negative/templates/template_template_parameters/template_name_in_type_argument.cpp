template<class T> struct Box {};
template<class T> struct Holder {};
Holder<Box> invalid;
int main() {}
