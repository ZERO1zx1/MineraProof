# `backend/chain-anchor/` — Solidity Contract ABI, `alloy` Worker & Reorg Safety Spec (v9.0)

## 1. Smart Contract Specification (`CarbonPassportAnchor.sol`)
- **Compiler & Base:** Solidity `^0.8.24`, OpenZeppelin Contracts v5 **`AccessControlDefaultAdminRules`** (`initialDelay = 2 days`, 2-step admin transfer — never bare `Ownable`) + `EIP712("MineraProofAnchor", "1")`.
- **Roles:** `bytes32 public constant ANCHOR_ROLE = keccak256("ANCHOR_ROLE");` granted exclusively to the `chain-anchor` relayer address.
- **Minimal Storage (Gas-Optimized Replay Protection):**
  - `mapping(bytes32 => uint64) public anchoredAt;` (maps `commitmentHash => block.timestamp`; `0` means not yet anchored).
  - `mapping(bytes32 => uint64) public latestAnchoredRev;` (maps `lotIdHash => monotonic revision`).
  - `mapping(address => uint256) public nonces;` (sequential EIP-712 replay protection).
- **Canonical Events (`LOG4` ~2,387 gas vs. 22,100 gas `SSTORE`):**
  - `event PassportAnchored(bytes32 indexed lotIdHash, uint64 indexed rev, bytes32 indexed docHash, bytes32 geoHash, uint8 status, uint64 timestamp);`
  - `event PassportVoided(bytes32 indexed lotIdHash, uint64 indexed rev, bytes32 reasonHash, uint64 timestamp);`
  - `event AuditHeadAnchored(bytes32 indexed chainIdHash, uint64 indexed seq, bytes32 currHash, uint64 timestamp);`
- **Core Functions:**
  - `anchorLot(bytes32 lotIdHash, uint64 rev, bytes32 docHash, bytes32 geoHash, uint8 status) external onlyRole(ANCHOR_ROLE)` — reverts `AlreadyAnchored()` if `anchoredAt[docHash] != 0` or `NonMonotonicRevision()` if `rev <= latestAnchoredRev[lotIdHash]`.
  - `anchorLotBySig(...)` — EIP-712 delegated submit path with an explicit signer, per-signer monotonic nonce, deadline, strict ECDSA recovery, and `ANCHOR_ROLE` verification.
  - `anchorBatch(bytes32 merkleRoot, uint64 batchSeq, uint32 lotCount) external onlyRole(ANCHOR_ROLE)` — anchors Merkle root of up to 64 lots in `O(1)` gas.
  - `voidLot(bytes32 lotIdHash, uint64 rev, bytes32 reasonHash) external onlyRole(ANCHOR_ROLE)` — emits immutable `PassportVoided`.

## 2. Rust Relayer Worker (`alloy`)
- **Crate:** `alloy` (`alloy-core 1.7.3` / `alloy 2.4.0` — NEVER deprecated `ethers-rs`).
- **Networks & Live Gas Economics (Nov 2026):**
  - Local Dev / Stage Backup: **Anvil** (`chainId: 31337`).
  - Testnet / Production: **BNB Smart Chain** (`Testnet 97` / `Mainnet 56`, `0.45s` block time, `0.05 gwei` ≈ `$0.0015/tx`) or **opBNB L2** (`0.25s` block time, `~$0.001/tx`). Always query `eth_gasPrice` / `eth_feeHistory` dynamically.
- **Event-Driven Queue Loop (Never Per-Block):**
  1. Polls `lot_revisions WHERE state = 'QUEUED_FOR_ANCHOR' ORDER BY created_at ASC LIMIT 64`.
  2. Broadcasts tx via managed RPC (with secondary RPC failover) and marks `state = 'ANCHOR_SUBMITTED'`, `anchor_tx_hash = txHash`.
  3. Waits for fast finality (~1.875s / 4 blocks on BSC). Only on confirmed receipt does it update `state = 'ANCHORED_EFFECTIVE'` and advance `lots.effective_revision = rev_num`.
  4. If receipt is missing or reorged out after timeout, reverts `ANCHOR_SUBMITTED → QUEUED_FOR_ANCHOR` without touching `effective_revision`.
  5. Every 60 seconds, re-reads receipts for the latest finalized revisions. If a finalized tx disappears or is now attached to a different block, it records `ANCHOR_REORG_DETECTED`, requeues that revision, and rolls `effective_revision` back to the prior finalized revision.
