int main() {
    const int* p = 0;
    double* d = const_cast<double*>(p);
    (void)d;
}
