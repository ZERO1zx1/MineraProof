# `backend/chain-anchor/` — Solidity Contract ABI, `alloy` Worker & Reorg Safety Spec (v9.0)

## 1. Smart Contract Specification (`CarbonPassportAnchor.sol`)
- **Compiler & Base:** Solidity `^0.8.24`, OpenZeppelin Contracts v5 **`AccessControlDefaultAdminRules`** (`initialDelay = 2 days`, 2-step admin transfer — never bare `Ownable`) + `EIP712("MineraProofAnchor", "1")`.
- **Roles:** `bytes32 public constant ANCHOR_ROLE = keccak256("ANCHOR_ROLE");` granted exclusively to the `chain-anchor` relayer address.
- **Persistent Replay and Void State:**
  - `mapping(bytes32 => uint64) public anchoredAt;` (maps `commitmentHash => block.timestamp`; `0` means not yet anchored).
  - `mapping(bytes32 => uint64) public latestAnchoredRev;` (maps `lotIdHash => monotonic revision`).
  - `mapping(address => uint256) public nonces;` (sequential EIP-712 replay protection).
  - `voidCommitments(lotIdHash, rev)` returns the immutable reason commitment and inclusion block.
- **Canonical Events (`LOG4` ~2,387 gas vs. 22,100 gas `SSTORE`):**
  - `event PassportAnchored(bytes32 indexed lotIdHash, uint64 indexed rev, bytes32 indexed docHash, bytes32 geoHash, uint8 status, uint64 timestamp);`
  - `event PassportVoided(bytes32 indexed lotIdHash, uint64 indexed rev, bytes32 reasonHash, uint64 timestamp);`
  - `event AuditHeadAnchored(bytes32 indexed chainIdHash, uint64 indexed seq, bytes32 currHash, uint64 timestamp);`
- **Core Functions:**
  - `anchorLot(bytes32 lotIdHash, uint64 rev, bytes32 docHash, bytes32 geoHash, uint8 status) external onlyRole(ANCHOR_ROLE)` — reverts `AlreadyAnchored()` if `anchoredAt[docHash] != 0` or `NonMonotonicRevision()` if `rev <= latestAnchoredRev[lotIdHash]`.
  - `anchorLotBySig(...)` — EIP-712 delegated submit path with an explicit signer, per-signer monotonic nonce, deadline, strict ECDSA recovery, and `ANCHOR_ROLE` verification.
  - `anchorBatch(bytes32 merkleRoot, uint64 batchSeq, uint32 lotCount) external onlyRole(ANCHOR_ROLE)` — anchors Merkle root of up to 64 lots in `O(1)` gas.
  - `voidLot(bytes32 lotIdHash, uint64 rev, bytes32 reasonHash) external onlyRole(ANCHOR_ROLE)`
    permanently closes the currently anchored lot. The first call writes its
    reason commitment and emits `PassportVoided`; the same call is idempotent.
    An old/nonexistent revision, a zero or conflicting reason, or any attempt
    to anchor another revision after the void is rejected.

## 2. Rust Relayer: deployment and finality

- Configure `CHAIN_RPC_URL`, `CHAIN_EXPECTED_CHAIN_ID`, `CHAIN_ANCHOR_CONTRACT_ADDRESS`,
  `CHAIN_ANCHOR_PRIVATE_KEY` and `CHAIN_CONFIRMATIONS`. Start only after PostgreSQL
  migrations. The worker validates the chain ID and the presence of bytecode before
  broadcasting. Use a dedicated wallet with the contract's anchor role and a
  reliable RPC. A different chain/contract is a separate deployment; do not point
  a live database at it without a controlled migration.
- One worker is allowed per PostgreSQL database. It excludes synthetic lots and
  claims only the first pending revision per lot. A submitted transaction hash
  is persisted and reconciled after worker restart. Finalization requires the
  expected contract event, document/lot/revision/geometry hashes, and the
  configured number of confirmations. A missing receipt, ambiguous broadcast,
  mined revert, or unexpected event does **not** advance verification.
- Monitor the age of both submitted rows with a hash and rows without a hash.
  The send/DB-commit gap is not atomic. For ambiguous sends, check the sender,
  expected contract events, chain ID and pending nonce before an authorized
  operator repair; never mark the lot verified by hand or retry blindly.
- A bounded rotating receipt check reads finalized transactions. A re-inclusion
  in a different block hash or loss of the receipt invalidates the matching
  stored finality, records an audit event and queues the exact revision again.
  The former effective revision is cleared; an older PDF does not become valid
  again. Explicitly disputed or voided lots stay blocked.
- A single confirmation setting is not a guarantee against reorganizations.
  Run a dedicated testnet exercise from the actual deployment before enabling
  live anchoring. Keep production signing material out of local tests.


## 3. Revocation relay (migration 0017)

- A signed `BLOCK` for the assigned buyer, active contract and exact effective
  revision immediately voids the local lot and revokes its report in the same
  transaction as a durable intent. Neither missing positive approval evidence
  nor a chain outage may revive that report or any earlier report. The buyer's
  signed decision and opaque salt remain off-chain; the relay sends only the
  lot hash, revision number and blinded reason commitment.
- Public passport validity and revocation delivery are separate: locally void
  means invalid throughout `QUEUED` / `SUBMITTED` / `CONFIRMED` /
  `NEEDS_REVIEW`. Synthetic records are `LOCAL_ONLY` and do not enter the
  broadcast queue. Older voids lacking a revocation intent retain their local
  status and do not acquire retroactive chain proof.
- The worker persists known transaction hashes and monitors pending and
  finalized proofs. Recovery uses the contract's stored commitment, the exact
  event, a successful matching receipt and the canonical block at the
  configured depth. If a confirmed proof is removed by a reorg, only chain
  delivery is retried. The local void stays in place. A conflicting commitment,
  changed bound chain/contract or exhausted safe retries needs operator review.
- This relay requires a deployment of the **stateful** contract in this
  directory. Legacy event-only contracts lack `voidCommitments`. Do not repoint
  an existing database to a replacement contract or change chains without a
  separately authorized migration of the active anchor history.

### Local integration test

Compile the contract with the repository's Solidity build. Use a disposable
PostgreSQL database `mineraproof_void_test` with local user `void_test` and
a disposable loopback Anvil chain (ID 31337). Set
`MINERAPROOF_VOID_TEST_DB_URL`, `MINERAPROOF_VOID_TEST_RPC_URL`,
`MINERAPROOF_VOID_TEST_SIGNER` (Anvil test account only), and
`MINERAPROOF_VOID_TEST_CONTRACT_BIN` (compiled contract bytecode).
Then run:

```sh
cargo test -p mineraproof-chain-anchor --test void_postgres_anvil -- --ignored
```

The test mines and reverts local blocks. It verifies confirmation depth,
crash-window recovery, canonical reorg handling, and terminal local and
contract behavior. It must never target a persistent or public chain.
