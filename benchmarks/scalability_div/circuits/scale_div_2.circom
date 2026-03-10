pragma circom 2.1.6;

template ScaleDiv2() {
    signal input num0;
    signal input den0;
    signal input quo0;
    signal input num1;
    signal input den1;
    signal input quo1;
    signal output ok;

    // Bug instance 1: relation check without explicit non-zero divisor guard.
    quo0 * den0 === num0;

    // Bug instance 2: relation check without explicit non-zero divisor guard.
    quo1 * den1 === num1;

    ok <== 1;
}

component main = ScaleDiv2();
