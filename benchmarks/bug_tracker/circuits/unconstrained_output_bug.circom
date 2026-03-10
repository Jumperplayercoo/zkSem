pragma circom 2.1.6;

template UnconstrainedOutputBug() {
    signal input a;
    signal input b;
    signal output out;

    // Output assignment is not constrained to the computation relation.
    out <-- a + b;
}

component main = UnconstrainedOutputBug();
