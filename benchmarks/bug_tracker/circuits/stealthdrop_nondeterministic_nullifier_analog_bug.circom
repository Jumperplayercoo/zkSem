pragma circom 2.1.6;

template StealthdropNondeterministicNullifierAnalog() {
    signal input noteIndex;
    signal input sigR;
    signal input sigS;
    signal output nullifier;

    // Analog: index + signature pieces without strict bit-length / determinism guards.
    nullifier <== noteIndex + sigR + sigS;
}

component main = StealthdropNondeterministicNullifierAnalog();
