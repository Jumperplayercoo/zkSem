pragma circom 2.1.6;

template IndexBitlengthGapBug() {
    signal input noteIndex;
    signal input nonce;
    signal output nullifier;

    // No bit-length bound for noteIndex (e.g., expected 32 bits).
    nullifier <== noteIndex + nonce;
}

component main = IndexBitlengthGapBug();
