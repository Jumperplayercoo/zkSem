pragma circom 2.1.6;

template LessThan(n) {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template BigModRemainderUncheckedBug() {
    signal input a;
    signal input b;
    signal output ok;

    // Intended as a stand-in for "remainder not range constrained" bugs.
    // Uses LessThan without explicit Num2Bits checks.
    component lt = LessThan(8);
    lt.in[0] <== a;
    lt.in[1] <== b;
    lt.out === 1;

    ok <== 1;
}

component main = BigModRemainderUncheckedBug();
