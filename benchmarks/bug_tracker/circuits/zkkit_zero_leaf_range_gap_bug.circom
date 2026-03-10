pragma circom 2.1.6;

template ZkKitZeroLeafRangeGapBug() {
    signal input zeroValue;
    signal input depth;
    signal output root;

    // Analog of missing smart-contract range guard on zero leaf.
    root <== zeroValue + depth;
}

component main = ZkKitZeroLeafRangeGapBug();
