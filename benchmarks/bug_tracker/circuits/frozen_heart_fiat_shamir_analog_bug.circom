pragma circom 2.1.6;

template FrozenHeartFiatShamirAnalogBug() {
    signal input transcriptChallenge;
    signal input commitment;
    signal output proofValue;

    // transcriptChallenge is intentionally not bound to computation.
    proofValue <== commitment * commitment;
}

component main = FrozenHeartFiatShamirAnalogBug();
