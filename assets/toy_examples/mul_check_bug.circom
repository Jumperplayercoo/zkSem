pragma circom 2.1.6;

template MulCheckBug() {
    signal input a;
    signal input b;
    signal input c;   

    signal prod;

    // Bug: <-- does not constrain prod to equal a*b
    prod <-- a * b;

    // This only checks if prod == c, but prod can be set arbitrarily
    prod === c;
}

component main = MulCheckBug();