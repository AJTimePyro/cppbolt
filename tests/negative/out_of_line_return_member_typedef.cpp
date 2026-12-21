struct A {
    typedef int I;
    I f();
};

// The return type precedes the declarator-id, so class scope does not apply.
I A::f() { return 0; }
