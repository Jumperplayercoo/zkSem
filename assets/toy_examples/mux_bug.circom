pragma circom 2.1.6;

template MuxBug() {
    signal input a;
    signal input b;
    signal input s; // intended to be 0 or 1
    signal output out;

    // BUG: no constraint enforcing s is boolean
    // If s is not 0/1, this computes a meaningless "mix"
    out <== a*s + b*(1 - s);
}

component main = MuxBug();