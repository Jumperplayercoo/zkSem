pragma circom 2.1.6;

template MuxCorrect() {
    signal input a;
    signal input b;
    signal input s; // must be 0 or 1
    signal output out;

    // Enforce booleanity: s*(s-1)=0 => s ∈ {0,1}
    s * (s - 1) === 0;

    out <== a*s + b*(1 - s);
}

component main = MuxCorrect();