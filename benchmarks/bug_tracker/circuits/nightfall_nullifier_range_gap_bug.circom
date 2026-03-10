pragma circom 2.1.6;

template NightfallNullifierRangeGapBug() {
    signal input nullifierHash;
    signal input root;
    signal input recipient;
    signal output accepted;

    // Analog of missing nullifier < field range policy at boundary.
    accepted <== nullifierHash + root + recipient;
}

component main = NightfallNullifierRangeGapBug();
