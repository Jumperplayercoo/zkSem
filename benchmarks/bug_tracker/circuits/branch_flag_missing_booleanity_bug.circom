pragma circom 2.1.6;

template BranchFlagMissingBooleanityBug() {
    signal input flag;
    signal input x;
    signal output out;

    // Branch-like arithmetic selector without booleanity constraint on `flag`.
    signal pick;
    pick <== flag * x + (1 - flag) * 7;
    out <== pick;
}

component main = BranchFlagMissingBooleanityBug();
