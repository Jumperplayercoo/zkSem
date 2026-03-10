pragma circom 2.1.6;

template NullifierRangeGapBug() {
    signal input root;
    signal input nullifierHash;
    signal input recipient;
    signal output digest;

    // No range check on nullifierHash.
    digest <== root + nullifierHash + recipient;
}

component main = NullifierRangeGapBug();
