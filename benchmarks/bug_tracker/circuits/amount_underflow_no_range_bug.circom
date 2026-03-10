pragma circom 2.1.6;

template AmountUnderflowNoRangeBug() {
    signal input currentBalance;
    signal input withdrawAmount;
    signal output newBalance;

    // No range guard or <= relation check: can underflow modulo field.
    newBalance <== currentBalance - withdrawAmount;
}

component main = AmountUnderflowNoRangeBug();
