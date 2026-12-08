#![allow(unexpected_cfgs)]
// The pinocchio runtime reads at most 64 accounts, so a struct declaring 65 is rejected.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Wide {
    pub a0: Signer, pub a1: Signer, pub a2: Signer, pub a3: Signer, pub a4: Signer,
    pub a5: Signer, pub a6: Signer, pub a7: Signer, pub a8: Signer, pub a9: Signer,
    pub a10: Signer, pub a11: Signer, pub a12: Signer, pub a13: Signer, pub a14: Signer,
    pub a15: Signer, pub a16: Signer, pub a17: Signer, pub a18: Signer, pub a19: Signer,
    pub a20: Signer, pub a21: Signer, pub a22: Signer, pub a23: Signer, pub a24: Signer,
    pub a25: Signer, pub a26: Signer, pub a27: Signer, pub a28: Signer, pub a29: Signer,
    pub a30: Signer, pub a31: Signer, pub a32: Signer, pub a33: Signer, pub a34: Signer,
    pub a35: Signer, pub a36: Signer, pub a37: Signer, pub a38: Signer, pub a39: Signer,
    pub a40: Signer, pub a41: Signer, pub a42: Signer, pub a43: Signer, pub a44: Signer,
    pub a45: Signer, pub a46: Signer, pub a47: Signer, pub a48: Signer, pub a49: Signer,
    pub a50: Signer, pub a51: Signer, pub a52: Signer, pub a53: Signer, pub a54: Signer,
    pub a55: Signer, pub a56: Signer, pub a57: Signer, pub a58: Signer, pub a59: Signer,
    pub a60: Signer, pub a61: Signer, pub a62: Signer, pub a63: Signer, pub a64: Signer,
}

fn main() {}
