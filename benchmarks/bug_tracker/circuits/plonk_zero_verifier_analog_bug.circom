pragma circom 2.1.6;

template IsEqual() {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template PlonkZeroVerifierAnalogBug() {
    signal input Wz;
    signal input Wzw;
    signal output ok;

    // Point-validity check stand-in.
    component eq = IsEqual();
    eq.in[0] <== Wz;
    eq.in[1] <== Wzw;

    // Vulnerability analog: check output never enforced.
    ok <== 1;
}

component main = PlonkZeroVerifierAnalogBug();
