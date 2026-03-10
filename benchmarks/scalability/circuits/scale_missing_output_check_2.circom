pragma circom 2.1.6;

template IsEqual() {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template ScaleMissingOutputCheck2() {
    signal input a0;
    signal input b0;
    signal input a1;
    signal input b1;
    signal output ok;

    component eq0 = IsEqual();
    eq0.in[0] <== a0;
    eq0.in[1] <== b0;

    component eq1 = IsEqual();
    eq1.in[0] <== a1;
    eq1.in[1] <== b1;

    // Each comparator output is intentionally unchecked.
    ok <== 1;
}

component main = ScaleMissingOutputCheck2();
