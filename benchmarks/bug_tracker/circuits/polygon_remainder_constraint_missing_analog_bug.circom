pragma circom 2.1.6;

template LessThan(n) {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template PolygonRemainderConstraintMissingAnalogBug() {
    signal input divisor;
    signal input quotient;
    signal input remainder;
    signal input dividend;
    signal output ok;

    // Intended relation (modulo shape) but misses remainder < divisor enforcement.
    divisor * quotient + remainder === dividend;

    component lt = LessThan(16);
    lt.in[0] <== remainder;
    lt.in[1] <== divisor;

    // Vulnerability analog: lt.out is never checked.
    ok <== 1;
}

component main = PolygonRemainderConstraintMissingAnalogBug();
