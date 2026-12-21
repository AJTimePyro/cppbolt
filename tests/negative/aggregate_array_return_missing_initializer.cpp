struct Box { Box() = delete; Box(int) {} };
struct Row { Box boxes[2]; };
Row make() { return Row{{Box(1)}}; }
int main() {}
