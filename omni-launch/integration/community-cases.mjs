import assert from 'node:assert/strict';
import { spl, send, rejects, runCase, balance, launchState, communityState,
  distributionState, mature, sha } from './runtime.mjs';
import { setup, ORIGINAL, SALE_CAP, QUEST_BUDGET, COMPETITION_BUDGET } from './fixtures.mjs';
import { swapInstruction, graduateInstruction, releaseTeamInstruction } from '../../../scripts/omni-launch/instructions.mjs';
import { prepareCommunityPlan } from '../../../scripts/omni-launch/community-plan.mjs';
import { initializeCommunityInstruction, communityAddresses, proposeCommunityInstruction,
  approveCommunityInstruction, activateCommunityInstruction, claimCommunityInstruction } from '../../../scripts/omni-launch/community-instructions.mjs';

export const CASE_IDS = Array.from({ length: 11 }, (_, i) => `COMM-${String(i + 1).padStart(2, '0')}`);
const id = name => sha(`controlled-community-fixture:${name}`);
const termsInput = (h, nonce, category, reserveBefore, awards) => ({ ...h.input, nonce, category,
  reserveBefore, policyDigest: id('unapproved-fixture-policy'), calculationDigest: id(`calculation-${nonce}`), awards });
const award = (name, owner, amount, points) => ({ receiptId: id(name), owner: owner.toBase58(), amount, points });
const propose = (h, p) => proposeCommunityInstruction({ ...h.input, governor: h.payer.publicKey.toBase58(), terms: p.terms });
const addresses = (h, p) => communityAddresses({ ...h.input, nonce: p.terms.nonce });
const activate = (h, p) => activateCommunityInstruction({ ...h.input, nonce: p.terms.nonce });
const approve = (h, p, governor) => approveCommunityInstruction({ ...h.input, nonce: p.terms.nonce, governor: governor.toBase58() });
const claim = (h, p, index, recipient, patch = {}) => claimCommunityInstruction({ ...h.input,
  nonce: p.terms.nonce, claim: { ...p.claims[index], ...patch }, recipient: recipient.toBase58() });
const custody = async h => ({ config: await communityState(h), vault: await balance(h, h.a.community) });

function teamRelease(h, recipient = h.reserveVault) {
  const instruction = releaseTeamInstruction(h.input);
  // Deliberate adversarial mutation exists only in this local test harness.
  instruction.keys[4] = { ...instruction.keys[4], pubkey: recipient };
  return instruction;
}

/** Real signed local transactions only; every negative case needs an executed chain rejection. */
export async function execute(h) {
  await runCase(h, 'COMM-01', async () => {
    await setup(h);
    const mint = await spl.getMint(h.rpc, h.mint);
    assert.equal(mint.supply, ORIGINAL); assert.equal(mint.mintAuthority, null); assert.equal(mint.freezeAuthority, null);
    assert.equal(await balance(h, h.a.community), ORIGINAL * 7n / 10n);
    assert.equal(await balance(h, h.a.team), ORIGINAL / 10n);
    assert.equal(await balance(h, h.a.base), ORIGINAL / 5n);
    return { scope: 'fresh classic-token local fixture; no approved production economics' };
  });
  await runCase(h, 'COMM-02', async () => {
    const i = { ...h.input, initializer: h.payer.publicKey.toBase58(), questBudget: QUEST_BUDGET,
      competitionBudget: COMPETITION_BUDGET, approvers: [] };
    await rejects(h, 'bootstrap-single-signature', [initializeCommunityInstruction(i)], [], 6012);
    assert.equal(await h.rpc.getAccountInfo(h.a.config), null);
    await send(h, 'bootstrap-independent-approvals', [initializeCommunityInstruction({ ...i,
      approvers: [h.governor.publicKey.toBase58()] })], [h.governor]);
    await rejects(h, 'bootstrap-cannot-replace-partition', [initializeCommunityInstruction({ ...i,
      approvers: [h.governor.publicKey.toBase58()] })], [h.governor]);
    const c = await communityState(h);
    assert.equal(c.questBudget, QUEST_BUDGET); assert.equal(c.competitionBudget, COMPETITION_BUDGET);
  });
  h.quest = prepareCommunityPlan(termsInput(h, '0', 'quest', QUEST_BUDGET, [
    award('quest-alice', h.alice.publicKey, '10000000', '10'),
    award('quest-bob', h.bob.publicKey, '20000000', '20'),
  ]));
  await runCase(h, 'COMM-03', async () => {
    const before = await custody(h);
    await rejects(h, 'pre-graduation-award-publication', [propose(h, h.quest)]);
    await rejects(h, 'early-graduation', [graduateInstruction({ ...h.input, quoteMint: h.quoteMint.toBase58() })]);
    await rejects(h, 'early-team-release', [teamRelease(h)]);
    assert.deepEqual(await custody(h), before);
  });
  await runCase(h, 'COMM-04', async () => {
    const before = await balance(h, h.traderQuote);
    await send(h, 'terminal-curve-buy', [swapInstruction({ ...h.input,
      quoteMint: h.quoteMint.toBase58(), trader: h.payer.publicKey.toBase58(),
      traderBase: h.traderBase.toBase58(), traderQuote: h.traderQuote.toBase58(), phase: 'curve', direction: 'buy',
      amountIn: '6000000000', minimumOut: SALE_CAP, validUntilSlot: BigInt(await h.rpc.getSlot()) + 15000n })]);
    let s = await launchState(h); assert.equal(s.phase, 1); assert.equal(s.soldTokens, SALE_CAP);
    assert.ok(before - await balance(h, h.traderQuote) < 6_000_000_000n);
    await send(h, 'graduate-real-custom-pool', [graduateInstruction({ ...h.input, quoteMint: h.quoteMint.toBase58() })]);
    s = await launchState(h); assert.equal(s.phase, 2); assert.ok(s.initialPoolQuote >= 5_000_000_000n);
    assert.equal(await balance(h, h.a.poolQuote), s.initialPoolQuote);
    assert.equal(await balance(h, h.a.poolBase), s.initialPoolBase);
    const residualBase = await balance(h, h.a.base);
    assert.equal(residualBase, ORIGINAL / 5n - SALE_CAP - s.initialPoolBase);
    assert.equal(await balance(h, h.a.community), ORIGINAL * 7n / 10n);
    assert.equal(await balance(h, h.a.team), ORIGINAL / 10n);
    return { graduationSlot: s.graduationSlot, initialPoolQuote: s.initialPoolQuote, initialPoolBase: s.initialPoolBase, residualBase };
  });
  await runCase(h, 'COMM-05', async () => {
    const before = await custody(h);
    await rejects(h, 'threshold-cannot-bypass-positive-delay', [propose(h, h.quest),
      approve(h, h.quest, h.governor.publicKey), activate(h, h.quest)], [h.governor], 6013);
    assert.equal(await h.rpc.getAccountInfo(addresses(h, h.quest).distribution), null);
    assert.deepEqual(await custody(h), before);
    await send(h, 'queue-quest-exact-terms', [propose(h, h.quest)]);
    await rejects(h, 'one-governor-cannot-activate', [activate(h, h.quest)]);
    await send(h, 'same-governor-approval-retry', [approve(h, h.quest, h.payer.publicKey)]);
    assert.equal((await distributionState(h, addresses(h, h.quest).distribution)).approvals, 1);
    await rejects(h, 'inactive-award-cannot-claim', [claim(h, h.quest, 0, h.aliceTokens)], [h.alice]);
    assert.deepEqual(await custody(h), { ...before, config: { ...before.config, nextNonce: before.config.nextNonce + 1n } });
    const receipt = communityAddresses({ ...h.input, receiptId: h.quest.claims[0].receiptId }).receipt;
    assert.equal(await h.rpc.getAccountInfo(receipt), null);
  });
  await runCase(h, 'COMM-06', async () => {
    h.stale = prepareCommunityPlan(termsInput(h, '1', 'quest', QUEST_BUDGET,
      [award('stale-only', h.alice.publicKey, '1', '1')]));
    await send(h, 'queue-concurrent-reserve-snapshot', [propose(h, h.stale)]);
    await mature(h, [addresses(h, h.quest).distribution, addresses(h, h.stale).distribution]);
    await rejects(h, 'mature-one-signature-cannot-activate', [activate(h, h.quest)], [], 6012);
    for (const p of [h.quest, h.stale]) {
      await send(h, `second-governor-${p.terms.nonce}`, [approve(h, p, h.governor.publicKey)], [h.governor]);
    }
    await send(h, 'activate-quest-irrevocable-budget', [activate(h, h.quest)]);
    const before = await custody(h);
    await rejects(h, 'stale-quote-does-not-double-commit', [activate(h, h.stale)], [], 6011);
    await rejects(h, 'activation-replay', [activate(h, h.quest)], [], 6013);
    assert.deepEqual(await custody(h), before);
    assert.equal(before.config.questCommitted, 30_000_000n); assert.equal(before.config.questPaid, 0n);
    assert.equal(before.vault, ORIGINAL * 7n / 10n);
  });
  await runCase(h, 'COMM-07', async () => {
    const before = await custody(h);
    await rejects(h, 'award-owner-substitution', [claim(h, h.quest, 0, h.bobTokens,
      { owner: h.bob.publicKey.toBase58() })], [h.bob], 6014);
    await rejects(h, 'award-recipient-not-owned', [claim(h, h.quest, 0, h.bobTokens)], [h.alice]);
    const proof = structuredClone(h.quest.claims[0].proof); proof[0].amount = '20000001';
    await rejects(h, 'sum-proof-sibling-tampering', [claim(h, h.quest, 0, h.aliceTokens, { proof })], [h.alice], 6014);
    assert.deepEqual(await custody(h), before);
    assert.equal(await balance(h, h.aliceTokens), 0n); assert.equal(await balance(h, h.bobTokens), 0n);
  });
  await runCase(h, 'COMM-08', async () => {
    await send(h, 'claim-alice-exact-award', [claim(h, h.quest, 0, h.aliceTokens)], [h.alice]);
    const before = await custody(h);
    await rejects(h, 'permanent-business-receipt-replay', [claim(h, h.quest, 0, h.aliceTokens)], [h.alice]);
    assert.deepEqual(await custody(h), before);
    await send(h, 'claim-bob-exact-award', [claim(h, h.quest, 1, h.bobTokens)], [h.bob]);
    const c = await communityState(h);
    assert.equal(c.questPaid, 30_000_000n); assert.equal(c.questCommitted, 30_000_000n);
    assert.equal(await balance(h, h.aliceTokens), 10_000_000n);
    assert.equal(await balance(h, h.bobTokens), 20_000_000n);
    const a = communityAddresses({ ...h.input, receiptId: h.quest.claims[0].receiptId });
    const receipt = await h.rpc.getAccountInfo(a.receipt);
    assert.ok(receipt.owner.equals(h.program)); assert.equal(receipt.data.length, 161);
    assert.equal(receipt.data.readBigUInt64LE(136), 10_000_000n);
    assert.equal(receipt.data.readBigUInt64LE(144), 10n);
  });
  await runCase(h, 'COMM-09', async () => {
    h.competition = prepareCommunityPlan(termsInput(h, '2', 'competition', COMPETITION_BUDGET, [
      award('quest-alice', h.alice.publicKey, '5000000', '0'),
      award('contest-bob', h.bob.publicKey, '5000000', '0'),
    ]));
    const invalid = { ...h.competition, terms: { ...h.competition.terms, points: '1' } };
    await rejects(h, 'competition-cannot-consume-quest-points', [propose(h, invalid)], [], 6010);
    await send(h, 'queue-independent-competition-prizes', [propose(h, h.competition)]);
    await send(h, 'approve-competition', [approve(h, h.competition, h.governor.publicKey)], [h.governor]);
    await mature(h, [addresses(h, h.competition).distribution]);
    await send(h, 'activate-competition', [activate(h, h.competition)]);
    const before = await custody(h);
    await rejects(h, 'receipt-cannot-reappear-under-another-category',
      [claim(h, h.competition, 0, h.aliceTokens)], [h.alice]);
    assert.deepEqual(await custody(h), before);
    await send(h, 'claim-independent-competition-prize', [claim(h, h.competition, 1, h.bobTokens)], [h.bob]);
    const c = await communityState(h);
    assert.equal(c.questCommitted, 30_000_000n); assert.equal(c.questPaid, 30_000_000n);
    assert.equal(c.competitionCommitted, 10_000_000n); assert.equal(c.competitionPaid, 5_000_000n);
    return { intentionalUnclaimableDuplicateFixture: '5 OMNI remains committed; no administrative reclaim exists' };
  });
  await runCase(h, 'COMM-10', async () => {
    const before = await communityState(h), oldVault = await balance(h, h.a.community);
    await send(h, 'unsolicited-community-donation', [spl.createTransferCheckedInstruction(h.traderBase,
      h.mint, h.a.community, h.payer.publicKey, 1n, 6)]);
    assert.deepEqual(await communityState(h), before); assert.equal(await balance(h, h.a.community), oldVault + 1n);
    const p = prepareCommunityPlan(termsInput(h, '3', 'competition', COMPETITION_BUDGET - 10_000_000n,
      [award('over-budget', h.bob.publicKey, '1', '0')]));
    p.terms.amount = COMPETITION_BUDGET.toString();
    await rejects(h, 'donations-do-not-expand-category-budget', [propose(h, p)]);
    assert.deepEqual(await communityState(h), before);
  });
  await runCase(h, 'COMM-11', async () => {
    const community = await custody(h);
    await rejects(h, 'team-cannot-release-to-personal-account', [teamRelease(h, h.aliceTokens)]);
    await send(h, 'release-team-only-to-governed-reserve', [teamRelease(h)]);
    assert.equal(await balance(h, h.reserveVault), ORIGINAL / 10n);
    await rejects(h, 'team-release-replay', [teamRelease(h)]);
    assert.deepEqual(await custody(h), community);
    assert.equal(await balance(h, h.a.community), ORIGINAL * 7n / 10n - 35_000_000n + 1n);
    return { unpaidCompetitionObligation: '5000000', newlyApprovedProductionPolicy: false };
  });
}
