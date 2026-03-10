pragma circom 2.1.6;

template LessThan(n) {
    signal input in[2];
    signal output out;

    // Toy comparator body (not cryptographically correct, intentionally minimal).
    out <== in[0] - in[1];
}

template ComparatorOutputIgnoredBug() {
    signal input a;
    signal input b;
    signal output ok;

    component lt = LessThan(8);
    lt.in[0] <== a;
    lt.in[1] <== b;

    // Vulnerability pattern: lt.out is never checked.
    ok <== 1;
}

component main = ComparatorOutputIgnoredBug();
