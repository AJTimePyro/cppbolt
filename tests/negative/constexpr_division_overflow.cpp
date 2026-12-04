// Negative test: integer overflow in constant expression division
int arr[(-9223372036854775807LL - 1) / -1LL];

int main() {
    return 0;
}
