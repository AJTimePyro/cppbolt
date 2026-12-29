#include <iostream>
int main() {
    int arr[5];
    long long ll;
    wchar_t wc;
    char16_t c16;
    std::cout << sizeof(int) << " " << alignof(int) << " " << sizeof(arr) << " "
              << sizeof(arr) / sizeof(int) << std::endl;
    std::cout << sizeof(ll) << " " << sizeof(wc) << " " << sizeof(c16) << " "
              << alignof(wchar_t) << std::endl;
    std::cout << sizeof(arr[0]) << std::endl;
    return 0;
}
