pragma circom 2.1.6;

template SideEffectFreeAssignmentBug() {
    signal input a;
    signal input b;
    signal output out;

    signal lout;
    // Assigned value never contributes to constraints.
    lout <-- a + b;

    out <== a + b;
}

component main = SideEffectFreeAssignmentBug();
