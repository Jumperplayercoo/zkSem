pragma circom 2.1.6;

template LessThan(n) {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template LessThanTwoUnconstrainedBug() {
    signal input in;
    signal output ok;

    component lt = LessThan(8);
    lt.in[0] <== in;
    lt.in[1] <== 2;
    lt.out === 1;

    ok <== 1;
}

component main = LessThanTwoUnconstrainedBug();
