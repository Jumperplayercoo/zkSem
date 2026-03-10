pragma circom 2.1.6;

template LessThan(n) {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template ZkEmailByteRangeGapAnalogBug() {
    signal input msgByte;
    signal input marker;
    signal output ok;

    component lt = LessThan(8);
    lt.in[0] <== msgByte;
    lt.in[1] <== 255;
    lt.out === 1;

    ok <== marker;
}

component main = ZkEmailByteRangeGapAnalogBug();
