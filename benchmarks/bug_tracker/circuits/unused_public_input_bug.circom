pragma circom 2.1.6;

template UnusedPublicInputBug() {
    signal input used;
    signal input ghost;
    signal output out;

    // `ghost` is unused, matching "unused public input optimized out" class.
    out <== used + 1;
}

component main = UnusedPublicInputBug();
