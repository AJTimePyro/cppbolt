template<class T> int pick(int) { return 1; }
int main() { return pick<int, char>(0); }
