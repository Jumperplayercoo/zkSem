pragma circom 2.1.6;

template LessThan(n) {
    signal input in[2];
    signal output out;

    // Toy body only to keep the example self-contained.
    out <== in[0] - in[1];
}

template RangeProofLikeNoNum2BitsBug(bits) {
    signal input in;
    signal input max_abs_value;

    component lowerBound = LessThan(bits);
    component upperBound = LessThan(bits);

    lowerBound.in[0] <== max_abs_value + in;
    lowerBound.in[1] <== 0;
    lowerBound.out === 0;

    upperBound.in[0] <== 2 * max_abs_value;
    upperBound.in[1] <== max_abs_value + in;
    upperBound.out === 0;
}

component main = RangeProofLikeNoNum2BitsBug(8);
