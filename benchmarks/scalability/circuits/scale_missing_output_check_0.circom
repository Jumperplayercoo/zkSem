pragma circom 2.1.6;

template IsEqual() {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template ScaleMissingOutputCheck0() {
    signal input a0;
    signal input b0;
    signal output ok;

    component eq0 = IsEqual();
    eq0.in[0] <== a0;
    eq0.in[1] <== b0;

    // Baseline: comparator output is consumed, so no missing-output-check bug.
    ok <== eq0.out + 1;
}

component main = ScaleMissingOutputCheck0();