pragma circom 2.1.6;

template ScaleDiv10() {
    signal input num0;
    signal input den0;
    signal input quo0;
    signal input num1;
    signal input den1;
    signal input quo1;
    signal input num2;
    signal input den2;
    signal input quo2;
    signal input num3;
    signal input den3;
    signal input quo3;
    signal input num4;
    signal input den4;
    signal input quo4;
    signal input num5;
    signal input den5;
    signal input quo5;
    signal input num6;
    signal input den6;
    signal input quo6;
    signal input num7;
    signal input den7;
    signal input quo7;
    signal input num8;
    signal input den8;
    signal input quo8;
    signal input num9;
    signal input den9;
    signal input quo9;
    signal output ok;

    // Bug instance 1: relation check without explicit non-zero divisor guard.
    quo0 * den0 === num0;

    // Bug instance 2: relation check without explicit non-zero divisor guard.
    quo1 * den1 === num1;

    // Bug instance 3: relation check without explicit non-zero divisor guard.
    quo2 * den2 === num2;

    // Bug instance 4: relation check without explicit non-zero divisor guard.
    quo3 * den3 === num3;

    // Bug instance 5: relation check without explicit non-zero divisor guard.
    quo4 * den4 === num4;

    // Bug instance 6: relation check without explicit non-zero divisor guard.
    quo5 * den5 === num5;

    // Bug instance 7: relation check without explicit non-zero divisor guard.
    quo6 * den6 === num6;

    // Bug instance 8: relation check without explicit non-zero divisor guard.
    quo7 * den7 === num7;

    // Bug instance 9: relation check without explicit non-zero divisor guard.
    quo8 * den8 === num8;

    // Bug instance 10: relation check without explicit non-zero divisor guard.
    quo9 * den9 === num9;

    ok <== 1;
}

component main = ScaleDiv10();
