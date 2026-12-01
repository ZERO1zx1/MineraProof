// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.24;

import {AccessControlDefaultAdminRules} from "@openzeppelin/contracts/access/extensions/AccessControlDefaultAdminRules.sol";
import {ECDSA} from "@openzeppelin/contracts/utils/cryptography/ECDSA.sol";
import {EIP712} from "@openzeppelin/contracts/utils/cryptography/EIP712.sol";

contract CarbonPassportAnchor is AccessControlDefaultAdminRules, EIP712 {
    bytes32 public constant ANCHOR_ROLE = keccak256("ANCHOR_ROLE");
    bytes32 public constant ANCHOR_TYPEHASH = keccak256(
        "AnchorLot(address signer,bytes32 lotIdHash,uint64 rev,bytes32 docHash,bytes32 geoHash,uint8 status,uint256 nonce,uint256 deadline)"
    );

    mapping(bytes32 => uint64) public anchoredAt;
    mapping(bytes32 => uint64) public latestAnchoredRev;
    mapping(bytes32 => bool) public hasAnchoredLot;
    mapping(address => uint256) public nonces;

    struct VoidCommitment {
        bytes32 reasonHash;
        uint256 blockNumber;
    }
    mapping(bytes32 => mapping(uint64 => VoidCommitment)) public voidCommitments;

    error AlreadyAnchored();
    error NonMonotonicRevision();
    error SignatureExpired();
    error UnauthorizedSigner();
    error RevisionNotCurrent();
    error LotVoided();
    error InvalidVoidReason();
    error ConflictingVoidReason();

    event PassportAnchored(
        bytes32 indexed lotIdHash,
        uint64 indexed rev,
        bytes32 indexed docHash,
        bytes32 geoHash,
        uint8 status,
        uint64 timestamp
    );
    event PassportVoided(
        bytes32 indexed lotIdHash,
        uint64 indexed rev,
        bytes32 reasonHash,
        uint64 timestamp
    );
    event AuditHeadAnchored(
        bytes32 indexed chainIdHash,
        uint64 indexed seq,
        bytes32 currHash,
        uint64 timestamp
    );
    event BatchAnchored(bytes32 indexed merkleRoot, uint64 indexed batchSeq, uint32 lotCount, uint64 timestamp);

    constructor(address initialAdmin, address relayer)
        AccessControlDefaultAdminRules(2 days, initialAdmin)
        EIP712("MineraProofAnchor", "1")
    {
        _grantRole(ANCHOR_ROLE, relayer);
    }

    function anchorLot(
        bytes32 lotIdHash,
        uint64 rev,
        bytes32 docHash,
        bytes32 geoHash,
        uint8 status
    ) external onlyRole(ANCHOR_ROLE) {
        _anchorLot(lotIdHash, rev, docHash, geoHash, status);
    }

    function anchorLotBySig(
        address signer,
        bytes32 lotIdHash,
        uint64 rev,
        bytes32 docHash,
        bytes32 geoHash,
        uint8 status,
        uint256 deadline,
        bytes calldata signature
    ) external {
        if (block.timestamp > deadline) revert SignatureExpired();
        uint256 nonce = nonces[signer];
        bytes32 structHash = keccak256(
            abi.encode(
                ANCHOR_TYPEHASH,
                signer,
                lotIdHash,
                rev,
                docHash,
                geoHash,
                status,
                nonce,
                deadline
            )
        );
        address recovered = ECDSA.recover(_hashTypedDataV4(structHash), signature);
        if (recovered != signer || !hasRole(ANCHOR_ROLE, signer)) revert UnauthorizedSigner();
        nonces[signer] = nonce + 1;
        _anchorLot(lotIdHash, rev, docHash, geoHash, status);
    }

    function _anchorLot(
        bytes32 lotIdHash,
        uint64 rev,
        bytes32 docHash,
        bytes32 geoHash,
        uint8 status
    ) internal {
        if (anchoredAt[docHash] != 0) revert AlreadyAnchored();
        if (hasAnchoredLot[lotIdHash]) {
            uint64 latest = latestAnchoredRev[lotIdHash];
            if (voidCommitments[lotIdHash][latest].reasonHash != bytes32(0)) revert LotVoided();
            if (rev <= latest) revert NonMonotonicRevision();
        }
        anchoredAt[docHash] = uint64(block.timestamp);
        latestAnchoredRev[lotIdHash] = rev;
        hasAnchoredLot[lotIdHash] = true;
        emit PassportAnchored(lotIdHash, rev, docHash, geoHash, status, uint64(block.timestamp));
    }

    function anchorBatch(bytes32 merkleRoot, uint64 batchSeq, uint32 lotCount)
        external
        onlyRole(ANCHOR_ROLE)
    {
        require(lotCount > 0 && lotCount <= 64, "invalid lot count");
        emit BatchAnchored(merkleRoot, batchSeq, lotCount, uint64(block.timestamp));
    }

    function voidLot(bytes32 lotIdHash, uint64 rev, bytes32 reasonHash)
        external
        onlyRole(ANCHOR_ROLE)
    {
        if (reasonHash == bytes32(0)) revert InvalidVoidReason();
        VoidCommitment storage prior = voidCommitments[lotIdHash][rev];
        if (prior.reasonHash != bytes32(0)) {
            if (prior.reasonHash != reasonHash) revert ConflictingVoidReason();
            // Exact replays are harmless, including after an ambiguous broadcast.
            return;
        }
        if (!hasAnchoredLot[lotIdHash] || latestAnchoredRev[lotIdHash] != rev) {
            revert RevisionNotCurrent();
        }
        prior.reasonHash = reasonHash;
        prior.blockNumber = block.number;
        emit PassportVoided(lotIdHash, rev, reasonHash, uint64(block.timestamp));
    }

    function anchorAuditHead(bytes32 chainIdHash, uint64 seq, bytes32 currHash)
        external
        onlyRole(ANCHOR_ROLE)
    {
        emit AuditHeadAnchored(chainIdHash, seq, currHash, uint64(block.timestamp));
    }
}
