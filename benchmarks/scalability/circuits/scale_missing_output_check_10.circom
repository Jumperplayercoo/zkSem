pragma circom 2.1.6;

template IsEqual() {
    signal input in[2];
    signal output out;
    out <== in[0] - in[1];
}

template ScaleMissingOutputCheck10() {
    signal input a0;
    signal input b0;
    signal input a1;
    signal input b1;
    signal input a2;
    signal input b2;
    signal input a3;
    signal input b3;
    signal input a4;
    signal input b4;
    signal input a5;
    signal input b5;
    signal input a6;
    signal input b6;
    signal input a7;
    signal input b7;
    signal input a8;
    signal input b8;
    signal input a9;
    signal input b9;
    signal output ok;

    component eq0 = IsEqual();
    eq0.in[0] <== a0;
    eq0.in[1] <== b0;

    component eq1 = IsEqual();
    eq1.in[0] <== a1;
    eq1.in[1] <== b1;

    component eq2 = IsEqual();
    eq2.in[0] <== a2;
    eq2.in[1] <== b2;

    component eq3 = IsEqual();
    eq3.in[0] <== a3;
    eq3.in[1] <== b3;

    component eq4 = IsEqual();
    eq4.in[0] <== a4;
    eq4.in[1] <== b4;

    component eq5 = IsEqual();
    eq5.in[0] <== a5;
    eq5.in[1] <== b5;

    component eq6 = IsEqual();
    eq6.in[0] <== a6;
    eq6.in[1] <== b6;

    component eq7 = IsEqual();
    eq7.in[0] <== a7;
    eq7.in[1] <== b7;

    component eq8 = IsEqual();
    eq8.in[0] <== a8;
    eq8.in[1] <== b8;

    component eq9 = IsEqual();
    eq9.in[0] <== a9;
    eq9.in[1] <== b9;

    // Each comparator output is intentionally unchecked.
    ok <== 1;
}

component main = ScaleMissingOutputCheck10();
