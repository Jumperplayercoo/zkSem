pragma circom 2.1.6;

template IsEqual() {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template UnusedComponentOutputBug() {
    signal input a;
    signal input b;
    signal output ok;

    component eq = IsEqual();
    eq.in[0] <== a;
    eq.in[1] <== b;

    // eq.out never constrained/checked.
    ok <== 1;
}

component main = UnusedComponentOutputBug();
