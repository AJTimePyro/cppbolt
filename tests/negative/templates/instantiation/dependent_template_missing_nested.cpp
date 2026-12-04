// A nested class template must exist when named through the `template`
// disambiguator; this yields a substitution failure with no fallback.
struct NoMember { typedef int value_type; };

template <class U, class = typename U::template rebind<int>::other>
int select(U*) { return 1; }

int main() { return select((NoMember*)0); }
