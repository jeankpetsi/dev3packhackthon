// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Ownable} from "@openzeppelin/contracts/access/Ownable.sol";

/// Registre d'empreintes. Aucune donnée personnelle n'est acceptée.
contract ProofRegistry is Ownable {
    struct Record {
        bytes32 contentHash;
        uint16 version;
        uint64 anchoredAt;
        address relayer;
    }

    mapping(bytes32 => Record) private records;

    event Anchored(
        bytes32 indexed analysisHash,
        bytes32 contentHash,
        uint16 version,
        address relayer
    );

    constructor(address relayer) Ownable(relayer) {}

    function register(bytes32 analysisHash, bytes32 contentHash, uint16 version) external onlyOwner {
        require(analysisHash != bytes32(0), "hash vide");
        require(records[analysisHash].anchoredAt == 0, "deja ancree");
        records[analysisHash] = Record({
            contentHash: contentHash,
            version: version,
            anchoredAt: uint64(block.timestamp),
            relayer: msg.sender
        });
        emit Anchored(analysisHash, contentHash, version, msg.sender);
    }

    function getRecord(bytes32 analysisHash) external view returns (Record memory) {
        return records[analysisHash];
    }
}
