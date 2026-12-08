#![no_std]
//! WageVault — wage escrow on Soroban (Stellar testnet).
//!
//! An employer locks wages in this contract before work starts. The worker
//! can see the money is real and locked; the employer cannot quietly take
//! it back. At the agreed release time anyone can trigger payout to the
//! worker. Either side may open a dispute before release, which freezes
//! the funds until both sides co-sign a split — or, if nobody agrees
//! within the dispute window, the full amount refunds to the employer so
//! funds can never be locked forever.
//!
//! Asset: any Stellar Asset Contract (native XLM SAC on testnet by
//! default; USDC SAC is a drop-in replacement via `init`).

use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, token, Address, BytesN, Env, Vec,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[contracttype]
pub enum Status {
    Funded = 0,
    Released = 1,
    Disputed = 2,
    Resolved = 3,
    Refunded = 4,
}

#[derive(Clone)]
#[contracttype]
pub struct Escrow {
    pub id: u64,
    pub employer: Address,
    pub worker: Address,
    pub amount: i128,
    pub release_time: u64,
    pub memo_hash: BytesN<32>,
    pub status: Status,
    pub disputed_at: u64,
}

#[derive(Clone)]
#[contracttype]
enum DataKey {
    Token,
    DisputeWindow,
    NextId,
    Escrow(u64),
}

const DEFAULT_DISPUTE_WINDOW: u64 = 7 * 24 * 60 * 60; // 7 days, seconds

#[contract]
pub struct WageVault;

#[contractimpl]
impl WageVault {
    /// One-time setup: which asset contract to escrow, and how long a
    /// dispute may sit unresolved before a full refund is allowed.
    pub fn init(env: Env, token: Address, dispute_window_secs: u64) {
        if env.storage().instance().has(&DataKey::Token) {
            panic!("already initialized");
        }
        let window = if dispute_window_secs == 0 {
            DEFAULT_DISPUTE_WINDOW
        } else {
            dispute_window_secs
        };
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage()
            .instance()
            .set(&DataKey::DisputeWindow, &window);
        env.storage().instance().set(&DataKey::NextId, &1u64);
    }

    /// Employer funds a wage escrow. Funds move employer -> contract now,
    /// so the worker's pay is provably locked before work begins.
    pub fn create_escrow(
        env: Env,
        employer: Address,
        worker: Address,
        amount: i128,
        release_time: u64,
        memo_hash: BytesN<32>,
    ) -> u64 {
        employer.require_auth();
        if amount <= 0 {
            panic!("amount must be positive");
        }
        if release_time <= env.ledger().timestamp() {
            panic!("release_time must be in the future");
        }
        let id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextId)
            .unwrap_or(1);
        Self::token_client(&env).transfer(
            &employer,
            &env.current_contract_address(),
            &amount,
        );
        let escrow = Escrow {
            id,
            employer,
            worker,
            amount,
            release_time,
            memo_hash,
            status: Status::Funded,
            disputed_at: 0,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Escrow(id), &escrow);
        env.storage().instance().set(&DataKey::NextId, &(id + 1));
        env.events()
            .publish((symbol_short!("created"), id), amount);
        id
    }

    /// Pay the worker in full. Callable by anyone once the release time
    /// has passed — the worker never needs the employer's permission,
    /// and a third party (union, platform, family) can trigger it too.
    pub fn release(env: Env, id: u64) {
        let mut escrow = Self::load(&env, id);
        if escrow.status != Status::Funded {
            panic!("escrow is not in Funded state");
        }
        if env.ledger().timestamp() < escrow.release_time {
            panic!("release time not reached");
        }
        escrow.status = Status::Released;
        Self::store(&env, &escrow);
        Self::token_client(&env).transfer(
            &env.current_contract_address(),
            &escrow.worker,
            &escrow.amount,
        );
        env.events()
            .publish((symbol_short!("released"), id), escrow.amount);
    }

    /// Freeze an escrow before release. Only the employer or the worker
    /// may dispute; the dispute timestamp starts the refund clock.
    pub fn dispute(env: Env, id: u64, caller: Address) {
        caller.require_auth();
        let mut escrow = Self::load(&env, id);
        if caller != escrow.employer && caller != escrow.worker {
            panic!("only employer or worker may dispute");
        }
        if escrow.status != Status::Funded {
            panic!("escrow is not in Funded state");
        }
        if env.ledger().timestamp() >= escrow.release_time {
            panic!("too late to dispute: release time reached");
        }
        escrow.status = Status::Disputed;
        escrow.disputed_at = env.ledger().timestamp();
        Self::store(&env, &escrow);
        env.events().publish((symbol_short!("disputed"), id), caller);
    }

    /// Settle a dispute with a split both sides co-sign: `worker_amount`
    /// goes to the worker, the remainder refunds to the employer.
    pub fn resolve(env: Env, id: u64, worker_amount: i128) {
        let mut escrow = Self::load(&env, id);
        escrow.employer.require_auth();
        escrow.worker.require_auth();
        if escrow.status != Status::Disputed {
            panic!("escrow is not in Disputed state");
        }
        if worker_amount < 0 || worker_amount > escrow.amount {
            panic!("worker_amount out of range");
        }
        escrow.status = Status::Resolved;
        Self::store(&env, &escrow);
        let client = Self::token_client(&env);
        if worker_amount > 0 {
            client.transfer(
                &env.current_contract_address(),
                &escrow.worker,
                &worker_amount,
            );
        }
        let refund = escrow.amount - worker_amount;
        if refund > 0 {
            client.transfer(
                &env.current_contract_address(),
                &escrow.employer,
                &refund,
            );
        }
        env.events()
            .publish((symbol_short!("resolved"), id), worker_amount);
    }

    /// If a dispute sits unresolved past the dispute window, refund the
    /// employer in full. This is the anti-lockup guarantee: money in
    /// WageVault always has a dated exit.
    pub fn refund_timeout(env: Env, id: u64) {
        let mut escrow = Self::load(&env, id);
        if escrow.status != Status::Disputed {
            panic!("escrow is not in Disputed state");
        }
        let window: u64 = env
            .storage()
            .instance()
            .get(&DataKey::DisputeWindow)
            .unwrap_or(DEFAULT_DISPUTE_WINDOW);
        if env.ledger().timestamp() < escrow.disputed_at + window {
            panic!("dispute window not yet expired");
        }
        escrow.status = Status::Refunded;
        Self::store(&env, &escrow);
        Self::token_client(&env).transfer(
            &env.current_contract_address(),
            &escrow.employer,
            &escrow.amount,
        );
        env.events()
            .publish((symbol_short!("refunded"), id), escrow.amount);
    }

    pub fn get_escrow(env: Env, id: u64) -> Escrow {
        Self::load(&env, id)
    }

    /// All escrows paying a given worker (frontend "my wages" view).
    /// Linear scan is fine at hackathon scale; an indexer would serve
    /// this in production.
    pub fn list_by_worker(env: Env, worker: Address) -> Vec<Escrow> {
        let next: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextId)
            .unwrap_or(1);
        let mut out = Vec::new(&env);
        let mut id = 1u64;
        while id < next {
            if let Some(escrow) = env
                .storage()
                .persistent()
                .get::<DataKey, Escrow>(&DataKey::Escrow(id))
            {
                if escrow.worker == worker {
                    out.push_back(escrow);
                }
            }
            id += 1;
        }
        out
    }

    fn token_client(env: &Env) -> token::Client<'_> {
        let token: Address = env
            .storage()
            .instance()
            .get(&DataKey::Token)
            .expect("not initialized");
        token::Client::new(env, &token)
    }

    fn load(env: &Env, id: u64) -> Escrow {
        env.storage()
            .persistent()
            .get(&DataKey::Escrow(id))
            .expect("escrow not found")
    }

    fn store(env: &Env, escrow: &Escrow) {
        env.storage()
            .persistent()
            .set(&DataKey::Escrow(escrow.id), escrow);
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::{token::StellarAssetClient, BytesN};

    struct Fixture {
        env: Env,
        client: WageVaultClient<'static>,
        token: token::Client<'static>,
        employer: Address,
        worker: Address,
    }

    fn setup() -> Fixture {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(1_000);
        let admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(admin.clone());
        let token = token::Client::new(&env, &token_id.address());
        let employer = Address::generate(&env);
        let worker = Address::generate(&env);
        StellarAssetClient::new(&env, &token_id.address()).mint(&employer, &10_000);
        let contract_id = env.register(WageVault, ());
        let client = WageVaultClient::new(&env, &contract_id);
        client.init(&token_id.address(), &604_800);
        Fixture {
            env,
            client,
            token,
            employer,
            worker,
        }
    }

    fn memo(env: &Env) -> BytesN<32> {
        BytesN::from_array(env, &[7u8; 32])
    }

    #[test]
    fn happy_path_release_pays_worker() {
        let f = setup();
        let id = f
            .client
            .create_escrow(&f.employer, &f.worker, &3_000, &2_000, &memo(&f.env));
        assert_eq!(f.token.balance(&f.employer), 7_000);
        f.env.ledger().set_timestamp(2_000);
        f.client.release(&id);
        assert_eq!(f.token.balance(&f.worker), 3_000);
        assert_eq!(f.client.get_escrow(&id).status, Status::Released);
    }

    #[test]
    #[should_panic(expected = "release time not reached")]
    fn early_release_rejected() {
        let f = setup();
        let id = f
            .client
            .create_escrow(&f.employer, &f.worker, &3_000, &2_000, &memo(&f.env));
        f.client.release(&id);
    }

    #[test]
    fn dispute_then_resolve_splits() {
        let f = setup();
        let id = f
            .client
            .create_escrow(&f.employer, &f.worker, &3_000, &2_000, &memo(&f.env));
        f.client.dispute(&id, &f.employer);
        f.client.resolve(&id, &2_400); // 80% to worker
        assert_eq!(f.token.balance(&f.worker), 2_400);
        assert_eq!(f.token.balance(&f.employer), 7_600);
        assert_eq!(f.client.get_escrow(&id).status, Status::Resolved);
    }

    #[test]
    fn dispute_timeout_refunds_employer() {
        let f = setup();
        let id = f
            .client
            .create_escrow(&f.employer, &f.worker, &3_000, &2_000, &memo(&f.env));
        f.client.dispute(&id, &f.worker);
        f.env.ledger().set_timestamp(1_000 + 604_800);
        f.client.refund_timeout(&id);
        assert_eq!(f.token.balance(&f.employer), 10_000);
        assert_eq!(f.client.get_escrow(&id).status, Status::Refunded);
    }

    #[test]
    #[should_panic(expected = "only employer or worker may dispute")]
    fn outsider_cannot_dispute() {
        let f = setup();
        let id = f
            .client
            .create_escrow(&f.employer, &f.worker, &3_000, &2_000, &memo(&f.env));
        let outsider = Address::generate(&f.env);
        f.client.dispute(&id, &outsider);
    }

    #[test]
    fn list_by_worker_finds_escrows() {
        let f = setup();
        f.client
            .create_escrow(&f.employer, &f.worker, &1_000, &2_000, &memo(&f.env));
        f.client
            .create_escrow(&f.employer, &f.worker, &2_000, &3_000, &memo(&f.env));
        assert_eq!(f.client.list_by_worker(&f.worker).len(), 2);
    }
}
