#ifndef _MINI_STL_CTYPE_H_
#define _MINI_STL_CTYPE_H_

inline int iscntrl(int __c) { return (__c >= 0 && __c < 0x20) || __c == 0x7f; }
inline int isdigit(int __c) { return __c >= '0' && __c <= '9'; }
inline int islower(int __c) { return __c >= 'a' && __c <= 'z'; }
inline int isupper(int __c) { return __c >= 'A' && __c <= 'Z'; }
inline int isalpha(int __c) { return islower(__c) || isupper(__c); }
inline int isalnum(int __c) { return isalpha(__c) || isdigit(__c); }
inline int isblank(int __c) { return __c == ' ' || __c == '\t'; }
inline int isgraph(int __c) { return __c > 0x20 && __c < 0x7f; }
inline int isprint(int __c) { return __c >= 0x20 && __c < 0x7f; }
inline int ispunct(int __c) { return isgraph(__c) && !isalnum(__c); }
inline int isspace(int __c) {
    return __c == ' ' || __c == '\t' || __c == '\n' || __c == '\v' || __c == '\f' || __c == '\r';
}
inline int isxdigit(int __c) {
    return isdigit(__c) || (__c >= 'a' && __c <= 'f') || (__c >= 'A' && __c <= 'F');
}
inline int tolower(int __c) { return isupper(__c) ? __c - 'A' + 'a' : __c; }
inline int toupper(int __c) { return islower(__c) ? __c - 'a' + 'A' : __c; }

#endif
