pragma circom 2.1.6;

template AssignmentDivisionAliasBug() {
    signal input a;
    signal input b;
    signal output out;

    signal q;
    // Assignment only; not tied with q * b === a or b != 0.
    q <-- a / b;
    out <== q;
}

component main = AssignmentDivisionAliasBug();
