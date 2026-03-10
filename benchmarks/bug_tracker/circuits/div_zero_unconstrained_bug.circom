pragma circom 2.1.6;

template DivZeroUnconstrainedBug() {
    signal input a;
    signal input b;
    signal output q;

    // Missing non-zero check on b.
    q <-- a / b;
    q * b === a;
}

component main = DivZeroUnconstrainedBug();
