pragma circom 2.1.6;

template SummaUnconstrainedConstantAnalogBug() {
    signal input lhs;
    signal input rhs;
    signal output check;

    signal isLt;
    isLt <-- lhs < rhs ? 1 : 0;

    // check assigned as constant but never constrained to that constant.
    check <-- 1;
    check === isLt;
}

component main = SummaUnconstrainedConstantAnalogBug();
