#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Map, Symbol};

/// Maximum share expressed in basis points (100% == 10_000 bps).
const BPS_DENOMINATOR: u32 = 10_000;

/// Internal storage layout for the raid_split contract.
///
/// `Raid(raid_id)`             -> `Raid` struct describing the raid
/// `Claim(raid_id, member)`    -> `bool` whether the member already claimed
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Raid(Symbol),
    Claim(Symbol, Address),
}

/// On-chain representation of a single raid instance.
///
/// Shares are expressed in **basis points** (1/100 of a percent), so that a
/// 4-player even split is encoded as `2_500` for each member and the sum
/// must equal exactly `10_000` before the leader can deposit loot.
#[contracttype]
#[derive(Clone)]
pub struct Raid {
    /// Raid leader who opened the raid and is allowed to mutate it.
    pub leader: Address,
    /// Human readable name of the boss drop (e.g. "Dragonfang Blade").
    pub drop_name: Symbol,
    /// Total loot amount (in the smallest game-token unit) deposited by leader.
    pub total_amount: u64,
    /// `true` once at least one participant has claimed; used as a hint.
    pub settled: bool,
    /// Member address -> share in basis points.
    pub participants: Map<Address, u32>,
}

/// `raid_split` — trustless, on-chain distribution of in-game raid loot.
///
/// Unlike a generic bill-splitting contract, this dApp models the real
/// workflow of an MMORPG raid party: a leader opens a raid, signs up
/// participants with their negotiated share, deposits the boss drop value,
/// and every member claims their cut independently. No off-chain
/// settlement, no trusted treasurer.
#[contract]
pub struct RaidSplit;

#[contractimpl]
impl RaidSplit {
    /// Open a new raid under `raid_id` for the boss drop `drop_name`.
    ///
    /// The caller becomes the raid leader. A raid id can only be opened
    /// once. The caller must authorize the transaction.
    pub fn open_raid(env: Env, leader: Address, raid_id: Symbol, drop_name: Symbol) {
        leader.require_auth();

        let key = DataKey::Raid(raid_id.clone());
        if env.storage().instance().has(&key) {
            panic!("raid already exists");
        }

        let raid = Raid {
            leader: leader.clone(),
            drop_name,
            total_amount: 0,
            settled: false,
            participants: Map::new(&env),
        };
        env.storage().instance().set(&key, &raid);
    }

    /// Register `member` as a participant in `raid_id` with `share_bps`
    /// basis points of the final loot.
    ///
    /// Only the raid leader can call this. Shares must be `> 0`, `<= 10_000`
    /// and the running sum of all shares may not exceed `10_000` (i.e. 100%).
    pub fn add_participant(
        env: Env,
        leader: Address,
        raid_id: Symbol,
        member: Address,
        share_bps: u32,
    ) {
        leader.require_auth();

        if share_bps == 0 || share_bps > BPS_DENOMINATOR {
            panic!("invalid share_bps");
        }

        let key = DataKey::Raid(raid_id.clone());
        let mut raid: Raid = env
            .storage()
            .instance()
            .get(&key)
            .expect("raid not found");

        if raid.leader != leader {
            panic!("only leader can add participants");
        }
        if raid.settled {
            panic!("raid already settled");
        }
        if raid.total_amount != 0 {
            panic!("cannot add participants after deposit");
        }
        if raid.participants.get(member.clone()).is_some() {
            panic!("member already added");
        }

        let mut running_sum: u32 = 0;
        for s in raid.participants.values() {
            running_sum = running_sum.checked_add(s).expect("share overflow");
        }
        let new_sum = running_sum
            .checked_add(share_bps)
            .expect("share overflow");
        if new_sum > BPS_DENOMINATOR {
            panic!("shares would exceed 100%");
        }

        raid.participants.set(member, share_bps);
        env.storage().instance().set(&key, &raid);
    }

    /// Leader deposits the total loot value `amount` for `raid_id`.
    ///
    /// This can only be called once, and only after every registered share
    /// sums to exactly `10_000` bps. The contract does not move any real
    /// asset — it only records the agreed loot value on-chain.
    pub fn deposit_drop(env: Env, leader: Address, raid_id: Symbol, amount: u64) {
        leader.require_auth();

        if amount == 0 {
            panic!("amount must be > 0");
        }

        let key = DataKey::Raid(raid_id.clone());
        let mut raid: Raid = env
            .storage()
            .instance()
            .get(&key)
            .expect("raid not found");

        if raid.leader != leader {
            panic!("only leader can deposit");
        }
        if raid.settled {
            panic!("raid already settled");
        }
        if raid.total_amount != 0 {
            panic!("drop already deposited");
        }

        let mut sum: u32 = 0;
        for s in raid.participants.values() {
            sum = sum.checked_add(s).expect("share overflow");
        }
        if sum != BPS_DENOMINATOR {
            panic!("shares must sum to 10000 bps");
        }
        if raid.participants.len() == 0 {
            panic!("no participants");
        }

        raid.total_amount = amount;
        env.storage().instance().set(&key, &raid);
    }

    /// `member` claims their share of the deposited loot for `raid_id`.
    ///
    /// Returns the payout amount computed as
    /// `total_amount * share_bps / 10_000`. Each member can claim at most
    /// once. After the first claim the raid is flagged as `settled` for
    /// off-chain UIs to display.
    pub fn claim_share(env: Env, member: Address, raid_id: Symbol) -> u64 {
        member.require_auth();

        let raid_key = DataKey::Raid(raid_id.clone());
        let mut raid: Raid = env
            .storage()
            .instance()
            .get(&raid_key)
            .expect("raid not found");

        if raid.total_amount == 0 {
            panic!("no drop deposited");
        }

        let share_bps = raid
            .participants
            .get(member.clone())
            .expect("not a participant");
        if share_bps == 0 {
            panic!("zero share");
        }

        let claim_key = DataKey::Claim(raid_id.clone(), member.clone());
        if env.storage().instance().has(&claim_key) {
            panic!("already claimed");
        }

        // Compute payout with u128 to avoid intermediate overflow.
        let payout: u64 = ((raid.total_amount as u128)
            .checked_mul(share_bps as u128)
            .expect("payout overflow")
            / (BPS_DENOMINATOR as u128)) as u64;

        env.storage().instance().set(&claim_key, &true);
        raid.settled = true;
        env.storage().instance().set(&raid_key, &raid);

        payout
    }

    /// Returns `true` if at least one participant has already claimed from
    /// `raid_id`. Useful for UIs to render the raid as "settled".
    pub fn is_settled(env: Env, raid_id: Symbol) -> bool {
        let key = DataKey::Raid(raid_id);
        match env.storage().instance().get::<_, Raid>(&key) {
            Some(r) => r.settled,
            None => false,
        }
    }

    /// Returns `true` if `member` has already claimed their share of
    /// `raid_id`.
    pub fn has_claimed(env: Env, raid_id: Symbol, member: Address) -> bool {
        env.storage()
            .instance()
            .has(&DataKey::Claim(raid_id, member))
    }

    /// Read-only helper that returns the current `Raid` struct stored for
    /// `raid_id`. Useful for frontends to render the participant table
    /// and the deposited drop value.
    pub fn get_raid(env: Env, raid_id: Symbol) -> Raid {
        env.storage()
            .instance()
            .get(&DataKey::Raid(raid_id))
            .expect("raid not found")
    }
}
