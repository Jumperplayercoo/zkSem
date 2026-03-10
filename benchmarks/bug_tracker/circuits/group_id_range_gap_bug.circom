pragma circom 2.1.6;

template GroupIdRangeGapBug() {
    signal input groupId;
    signal input depth;
    signal input zeroValue;
    signal output out;

    // Smart-contract boundary analog: sensitive IDs/values with no range guard.
    out <== groupId + depth + zeroValue;
}

component main = GroupIdRangeGapBug();
