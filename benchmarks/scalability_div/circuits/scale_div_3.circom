pragma circom 2.1.6;

template ScaleDiv3() {
    signal input num0;
    signal input den0;
    signal input quo0;
    signal input num1;
    signal input den1;
    signal input quo1;
    signal input num2;
    signal input den2;
    signal input quo2;
    signal output ok;

    // Bug instance 1: relation check without explicit non-zero divisor guard.
    quo0 * den0 === num0;

    // Bug instance 2: relation check without explicit non-zero divisor guard.
    quo1 * den1 === num1;

    // Bug instance 3: relation check without explicit non-zero divisor guard.
    quo2 * den2 === num2;

    ok <== 1;
}

component main = ScaleDiv3();
