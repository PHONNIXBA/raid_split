# raid_split

## Project Title
raid_split

## Project Description
`raid_split` is a Soroban smart contract that lets an in-game raid party
distribute a boss drop on-chain with zero trust in a treasurer. The raid
leader opens a raid, signs up every party member with a pre-negotiated
share expressed in basis points, deposits the total loot value, and each
member independently claims their own cut. Unlike a generic bill-split
contract, `raid_split` models the actual MMORPG raid workflow (open raid
→ roster with shares → drop deposited → members claim) and refuses to
move any real XLM — it only records and releases the agreed loot
amounts so they can be settled by a companion game-token contract or an
off-chain payout system.

## Project Vision
The long-term goal is to make on-chain loot distribution feel native to
Web3 games: every drop is provably fair, every share is immutable, and
no party member can be rugged by a leader who quietly changes the
payout table. `raid_split` aims to become the canonical "post-raid
treasury" primitive that any Stellar-based guild, MMO, or play-and-earn
title can drop into their backend, so that the moment a boss dies the
reward is already split, signed, and ready to be claimed by every
contributor.

## Key Features
- **Raid lifecycle** — `open_raid` creates a new raid id, `deposit_drop`
  locks the total loot value, and `is_settled` reports when the first
  claim has been processed.
- **Per-member shares in basis points** — each participant is registered
  with a `share_bps` value (0–10 000). The contract enforces that the
  running sum never exceeds 100% and that the sum equals exactly 100%
  before the leader is allowed to deposit loot.
- **Leader-only administration** — adding participants and depositing
  the drop both require `require_auth()` from the address stored as
  `raid.leader`, preventing a hijacked member from rewriting the
  payout table.
- **One-claim-per-member guard** — `claim_share` writes a `Claim(raid,
  member)` flag so a member can never double-claim, even if the leader
  would try to replay the transaction.
- **Overflow-safe payout math** — the per-member payout is computed
  with `u128` intermediates (`total * bps / 10_000`) before being
  truncated back to `u64`, so it is safe against the usual
  "amount * share" intermediate overflow.
- **No real XLM transferred** — the contract is intentionally asset-
  agnostic; the recorded `amount` is an in-game value, leaving the
  actual token / NFT payout to a companion contract or the game
  backend. This keeps the on-chain footprint minimal and the audit
  surface small.

## Contract

- **Network:** Stellar Testnet (Public)
- **Scope:** gaming dApp — see `contracts/raid_split/src/lib.rs` for the full raid_split business logic.
- **Functions exposed:** see `Key Features` above and the `pub fn` list in `lib.rs`.
- **Contract ID:** `CB242OUQRCRPH6BWAZYMF3OGNDXGB6YK6LMUQFYHZOVFOU5WAAF5XJTD`
- **Explorer template:** `https://stellar.expert/explorer/testnet/tx/8ccf9800668ed70f3076e7a42bc04a13835da0c4616d9ec23bdc4f49a425e067`

## Future Scope
- **Multi-asset payouts** — extend `deposit_drop` to accept a Soroban
  `Token` contract address so the leader can lock a real SAC / custom
  token amount, and have `claim_share` perform an in-contract
  `token.transfer` to the member.
- **Role-based access** — promote specific members to "co-leader" so a
  guild officer can finish a settlement if the original leader goes
  inactive.
- **Refund path** — if no participant ever claims, allow a timelock
  after which the leader can recall the raid and free the storage slot.
- **On-chain roster UX** — emit Soroban events (`OpenRaid`,
  `ParticipantAdded`, `DropDeposited`, `ShareClaimed`) so game
  frontends and indexers can build a live raid feed without polling
  storage.
- **Cross-game loot registry** — publish a small companion contract
  that maps `Symbol` drop names to off-chain metadata (rarity, image,
  stats) so the `Raid.drop_name` field can drive rich UI in the game
  client.
- **Optional randomness for fair-share raids** — when the party has not
  pre-agreed on shares, integrate a verifiable random function to
  generate an even split automatically.

## Profile

- **Name:** <!-- Fill github name -->
- **Project:** `raid_split` (gaming)
- **Built with:** Soroban SDK 25, Rust, Stellar Testnet
