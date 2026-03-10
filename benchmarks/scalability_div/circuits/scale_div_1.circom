pragma circom 2.1.6;

template ScaleDiv1() {
    signal input num0;
    signal input den0;
    signal input quo0;
    signal output ok;

    // Bug instance 1: relation check without explicit non-zero divisor guard.
    quo0 * den0 === num0;

    ok <== 1;
}

component main = ScaleDiv1();
