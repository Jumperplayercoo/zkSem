pragma circom 2.1.6;

template MissingBooleanityMuxBug() {
    signal input a;
    signal input b;
    signal input s;
    signal output out;

    // Missing s*(s-1)===0 allows non-boolean selectors.
    out <== b + s * (a - b);
}

component main = MissingBooleanityMuxBug();
