pragma circom 2.1.6;

template ScaleDiv0() {
    signal input num0;
    signal input den0;
    signal input quo0;
    signal output ok;

    // Clean baseline: no vulnerable relation checks.
    ok <== num0 + den0 + quo0 + 1;
}

component main = ScaleDiv0();
