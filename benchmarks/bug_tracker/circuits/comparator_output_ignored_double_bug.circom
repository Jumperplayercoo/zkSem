pragma circom 2.1.6;

template IsEqual() {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template ComparatorOutputIgnoredDoubleBug() {
    signal input a;
    signal input b;
    signal input c;
    signal input d;
    signal output ok;

    component eq1 = IsEqual();
    eq1.in[0] <== a;
    eq1.in[1] <== b;

    component eq2 = IsEqual();
    eq2.in[0] <== c;
    eq2.in[1] <== d;

    // Neither eq1.out nor eq2.out is constrained.
    ok <== 1;
}

component main = ComparatorOutputIgnoredDoubleBug();
