const { expect } = require("chai");
const { ethers } = require("hardhat");

describe("ProofRegistry", function () {
  it("enregistre une empreinte et refuse le second enregistrement", async function () {
    const [relayer, other] = await ethers.getSigners();
    const Factory = await ethers.getContractFactory("ProofRegistry");
    const registry = await Factory.deploy(relayer.address);
    const analysisHash = ethers.id("analysis-1");
    const contentHash = ethers.id("contenu-1");

    await registry.register(analysisHash, contentHash, 1);
    const record = await registry.getRecord(analysisHash);

    expect(record.contentHash).to.equal(contentHash);
    expect(record.version).to.equal(1);
    await expect(registry.register(analysisHash, contentHash, 1)).to.be.revertedWith("deja ancree");
    await expect(
      registry.connect(other).register(ethers.id("analysis-2"), contentHash, 1),
    ).to.be.reverted;
  });
});
