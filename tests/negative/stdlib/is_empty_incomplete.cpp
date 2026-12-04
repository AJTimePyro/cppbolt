struct Incomplete;
static_assert(__is_empty(Incomplete), "incomplete");
int main() { return 0; }
