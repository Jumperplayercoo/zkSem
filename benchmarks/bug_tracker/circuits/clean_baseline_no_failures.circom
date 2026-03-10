pragma circom 2.1.6;

template CleanBaselineNoFailures() {
    signal input x;
    signal input y;
    signal output out;

    signal x_copy;
    signal y_copy;

    x_copy <== x;
    y_copy <== y;
    out <== x_copy + y_copy;
}

component main = CleanBaselineNoFailures();
