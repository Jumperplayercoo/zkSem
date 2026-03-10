pragma circom 2.1.6;

template PseZkevmOverflowAnalogBug() {
    signal input a;
    signal input n;
    signal input k;
    signal input r;
    signal output ok;

    // k*n + r === a without extra overflow guard analog.
    k * n + r === a;
    ok <== 1;
}

component main = PseZkevmOverflowAnalogBug();
