pragma circom 2.1.6;

template AssignedNotConstrainedMulBug() {
    signal input a;
    signal input b;
    signal input c;

    signal prod;

    // Intended relation is prod = a*b, but this assignment is unconstrained.
    prod <-- a * b;

    // This only ties prod to c, not to the multiplication relation.
    prod === c;
}

component main = AssignedNotConstrainedMulBug();
