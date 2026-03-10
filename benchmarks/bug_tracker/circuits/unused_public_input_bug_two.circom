pragma circom 2.1.6;

template UnusedPublicInputBugTwo() {
    signal input used;
    signal input ghost;
    signal output out;

    out <== used * used;
    // ghost intentionally unused
}

component main = UnusedPublicInputBugTwo();
