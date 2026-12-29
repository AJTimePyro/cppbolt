#include <cstdio>
#if '\101' == 65 && '\x41' == 65 && '\a' == 7 && '\3' == 3
#define PP_OK 1
#else
#define PP_OK 0
#endif
int main() {
    printf("%d %d %d %d %d %d %d %d %d\n", (int)'\a', (int)'\b', (int)'\f', (int)'\v',
           (int)'\n', (int)'\r', (int)'\t', (int)'\\', (int)'\'');
    printf("%d %d %d %d %d %d %d\n", (int)'\0', (int)'\3', (int)'\7', (int)'\77',
           (int)'\101', (int)'\x4', (int)'\x41');
    const char* s = "\x41\x42\101\7\"";
    printf("%d %d %d %d %s\n", (unsigned char)s[0], (unsigned char)s[1],
           (unsigned char)s[2], (unsigned char)s[3], s);
    printf("%d %d %d %d %d %d\n", (int)L'\101', (int)u'\x41', (int)U'\x41',
           (int)'\u0041', (int)'\U00000042', (int)L'\u00e9');
    printf("pp=%d\n", PP_OK);
    return 0;
}
