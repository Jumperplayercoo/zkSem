pragma circom 2.1.6;

template ProcessMessagesIndexGapBug() {
    signal input noteIndex;
    signal input nonce;
    signal output stateCode;

    // MACI-like analog: index-like input is used but not range-constrained.
    stateCode <== noteIndex + nonce;
}

component main = ProcessMessagesIndexGapBug();
