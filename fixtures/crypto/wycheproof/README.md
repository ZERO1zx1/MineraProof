# C2SP Wycheproof Ed25519 vectors

The [upstream fixture](https://github.com/C2SP/wycheproof/blob/c0cfeee0654850a5f407628a00381e6e685227cd/testvectors_v1/ed25519_test.json) and its Apache 2.0 license are copied from commit `c0cfeee0654850a5f407628a00381e6e685227cd`.

The Rust trust-core test uses these vectors with the gateway's strict verifier. It enforces all required valid and invalid results and rejects small-order public keys in the optional result group.
