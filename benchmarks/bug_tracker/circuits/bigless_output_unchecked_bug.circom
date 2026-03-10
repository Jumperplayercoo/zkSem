pragma circom 2.1.6;

template BigLessThan(n, k) {
    signal input a[k];
    signal input b[k];
    signal output out;
    out <== a[0] - b[0];
}

template BigLessThanOutputUncheckedBug() {
    signal input a;
    signal input b;
    signal output ok;

    component lt = BigLessThan(8, 2);
    lt.a[0] <== a;
    lt.a[1] <== b;
    lt.b[0] <== b;
    lt.b[1] <== a;

    // Vulnerability pattern: output not checked.
    ok <== 1;
}

component main = BigLessThanOutputUncheckedBug();
