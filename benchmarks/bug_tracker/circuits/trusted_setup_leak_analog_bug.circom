pragma circom 2.1.6;

template TrustedSetupLeakAnalogBug() {
    signal input toxicWasteHint;
    signal input statement;
    signal output proofValue;

    // Setup-dependent secret-like input is unused in relation.
    proofValue <== statement * statement;
}

component main = TrustedSetupLeakAnalogBug();
