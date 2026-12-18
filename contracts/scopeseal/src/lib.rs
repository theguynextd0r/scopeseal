//! ScopeSeal: on-chain permission-to-test records for penetration tests.
//!
//! A client (the asset owner) creates an engagement that names the tester,
//! the exact targets in scope, the testing window and a hash of the full
//! rules-of-engagement document, and locks the tester's payment in escrow.
//! The tester accepts the terms on-chain. From then on anyone (a SOC
//! analyst, an ISP abuse desk, a court) can ask the contract whether that
//! tester is authorized to test a given target right now.
//!
//! The client can revoke authorization at any moment (emergency stop).
//! The tester finishes by submitting the SHA-256 hash of the report; the
//! client approves payment, or it is released automatically once the
//! review period passes without a response. If the tester never reports,
//! the client can reclaim the escrow after the window and review period.
#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token,
    Address, BytesN, Env, String, Vec,
};

const MAX_TARGETS: u32 = 25;
const MAX_ENGAGEMENTS_PER_TESTER: u32 = 50;
const DAY_IN_LEDGERS: u32 = 17_280;
const TTL_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
const TTL_EXTEND_TO: u32 = 120 * DAY_IN_LEDGERS;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    NotFound = 1,
    EmptyScope = 2,
    TooManyTargets = 3,
    BadWindow = 4,
    BadAmount = 5,
    SameParty = 6,
    WrongStatus = 7,
    NotStarted = 8,
    ReviewPeriodOpen = 9,
    TooEarlyToReclaim = 10,
    TesterHasTooManyEngagements = 11,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Created by the client and funded; waiting for the tester to accept.
    Proposed,
    /// Accepted by the tester. Authorized while inside the time window.
    Active,
    /// The client pulled authorization (emergency stop).
    Revoked,
    /// The tester submitted the report hash; testing is over.
    Reported,
    /// Payment released to the tester.
    Paid,
    /// Cancelled before acceptance, or escrow reclaimed by the client.
    Cancelled,
}

/// Answer to "may this tester test this target right now?"
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    Authorized,
    NotFound,
    WrongTester,
    OutOfScope,
    NotAccepted,
    NotStarted,
    Expired,
    Revoked,
    Completed,
    Cancelled,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Engagement {
    pub client: Address,
    pub tester: Address,
    /// SEP-41 token used for payment (USDC, EURC, native XLM SAC, ...).
    pub token: Address,
    pub payment: i128,
    /// Exact targets in scope, e.g. "app.example.com" or "203.0.113.10".
    pub scope: Vec<String>,
    /// SHA-256 of the full signed rules-of-engagement document.
    pub terms_hash: BytesN<32>,
    pub starts_at: u64,
    pub ends_at: u64,
    /// How long the client has to review a report before payment auto-releases.
    pub review_secs: u64,
    pub status: Status,
    pub created_at: u64,
    pub accepted_at: u64,
    pub revoked_at: u64,
    pub report_hash: Option<BytesN<32>>,
    pub reported_at: u64,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    NextId,
    Engagement(u64),
    Tester(Address),
}

#[contractevent(topics = ["created"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Created {
    #[topic]
    pub id: u64,
    pub client: Address,
    pub tester: Address,
    pub payment: i128,
}

#[contractevent(topics = ["accepted"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Accepted {
    #[topic]
    pub id: u64,
}

#[contractevent(topics = ["revoked"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Revoked {
    #[topic]
    pub id: u64,
}

#[contractevent(topics = ["reported"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reported {
    #[topic]
    pub id: u64,
    pub report_hash: BytesN<32>,
}

#[contractevent(topics = ["paid"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paid {
    #[topic]
    pub id: u64,
    pub amount: i128,
    /// true if released because the review period ran out.
    pub auto: bool,
}

#[contractevent(topics = ["refunded"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refunded {
    #[topic]
    pub id: u64,
    pub amount: i128,
}

#[contract]
pub struct ScopeSeal;

#[contractimpl]
impl ScopeSeal {
    /// Client creates an engagement and locks the payment in escrow.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        env: Env,
        client: Address,
        tester: Address,
        token: Address,
        payment: i128,
        scope: Vec<String>,
        terms_hash: BytesN<32>,
        starts_at: u64,
        ends_at: u64,
        review_secs: u64,
    ) -> u64 {
        client.require_auth();
        if client == tester {
            panic_with_error!(&env, Error::SameParty);
        }
        if scope.is_empty() {
            panic_with_error!(&env, Error::EmptyScope);
        }
        if scope.len() > MAX_TARGETS {
            panic_with_error!(&env, Error::TooManyTargets);
        }
        if ends_at <= starts_at || ends_at <= env.ledger().timestamp() {
            panic_with_error!(&env, Error::BadWindow);
        }
        if payment < 0 {
            panic_with_error!(&env, Error::BadAmount);
        }

        if payment > 0 {
            token::Client::new(&env, &token).transfer(
                &client,
                env.current_contract_address(),
                &payment,
            );
        }

        let id: u64 = env.storage().instance().get(&DataKey::NextId).unwrap_or(0);
        env.storage().instance().set(&DataKey::NextId, &(id + 1));
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);

        let tkey = DataKey::Tester(tester.clone());
        let mut list: Vec<u64> = env
            .storage()
            .persistent()
            .get(&tkey)
            .unwrap_or(Vec::new(&env));
        if list.len() >= MAX_ENGAGEMENTS_PER_TESTER {
            panic_with_error!(&env, Error::TesterHasTooManyEngagements);
        }
        list.push_back(id);
        env.storage().persistent().set(&tkey, &list);
        env.storage()
            .persistent()
            .extend_ttl(&tkey, TTL_THRESHOLD, TTL_EXTEND_TO);

        let e = Engagement {
            client: client.clone(),
            tester: tester.clone(),
            token,
            payment,
            scope,
            terms_hash,
            starts_at,
            ends_at,
            review_secs,
            status: Status::Proposed,
            created_at: env.ledger().timestamp(),
            accepted_at: 0,
            revoked_at: 0,
            report_hash: None,
            reported_at: 0,
        };
        save(&env, id, &e);
        Created {
            id,
            client,
            tester,
            payment,
        }
        .publish(&env);
        id
    }

    /// Tester accepts the rules of engagement. Signed by the tester.
    pub fn accept(env: Env, id: u64) {
        let mut e = load(&env, id);
        e.tester.require_auth();
        expect(&env, &e, &[Status::Proposed]);
        e.status = Status::Active;
        e.accepted_at = env.ledger().timestamp();
        save(&env, id, &e);
        Accepted { id }.publish(&env);
    }

    /// Client cancels before the tester accepted. Refunds the escrow.
    pub fn cancel(env: Env, id: u64) {
        let mut e = load(&env, id);
        e.client.require_auth();
        expect(&env, &e, &[Status::Proposed]);
        refund(&env, id, &mut e);
    }

    /// Emergency stop: the client withdraws authorization immediately.
    pub fn revoke(env: Env, id: u64) {
        let mut e = load(&env, id);
        e.client.require_auth();
        expect(&env, &e, &[Status::Active]);
        e.status = Status::Revoked;
        e.revoked_at = env.ledger().timestamp();
        save(&env, id, &e);
        Revoked { id }.publish(&env);
    }

    /// Tester submits the SHA-256 of the report. Ends the testing phase.
    /// Also allowed after a revoke, so the tester can be paid for work done.
    pub fn submit_report(env: Env, id: u64, report_hash: BytesN<32>) {
        let mut e = load(&env, id);
        e.tester.require_auth();
        expect(&env, &e, &[Status::Active, Status::Revoked]);
        if env.ledger().timestamp() < e.starts_at {
            panic_with_error!(&env, Error::NotStarted);
        }
        e.status = Status::Reported;
        e.report_hash = Some(report_hash.clone());
        e.reported_at = env.ledger().timestamp();
        save(&env, id, &e);
        Reported { id, report_hash }.publish(&env);
    }

    /// Client accepts the report and releases the payment.
    pub fn approve(env: Env, id: u64) {
        let mut e = load(&env, id);
        e.client.require_auth();
        expect(&env, &e, &[Status::Reported]);
        pay(&env, id, &mut e, false);
    }

    /// Anyone can release payment once the review period has passed
    /// without the client approving.
    pub fn claim(env: Env, id: u64) {
        let mut e = load(&env, id);
        expect(&env, &e, &[Status::Reported]);
        if env.ledger().timestamp() < e.reported_at + e.review_secs {
            panic_with_error!(&env, Error::ReviewPeriodOpen);
        }
        pay(&env, id, &mut e, true);
    }

    /// Client takes the escrow back if no report arrived by the end of the
    /// window plus the review period.
    pub fn reclaim(env: Env, id: u64) {
        let mut e = load(&env, id);
        e.client.require_auth();
        expect(&env, &e, &[Status::Active, Status::Revoked]);
        if env.ledger().timestamp() < e.ends_at + e.review_secs {
            panic_with_error!(&env, Error::TooEarlyToReclaim);
        }
        refund(&env, id, &mut e);
    }

    /// May `tester` test `target` under engagement `id` right now?
    pub fn check(env: Env, id: u64, tester: Address, target: String) -> Verdict {
        match env
            .storage()
            .persistent()
            .get::<_, Engagement>(&DataKey::Engagement(id))
        {
            Some(e) => verdict(&env, &e, &tester, &target),
            None => Verdict::NotFound,
        }
    }

    /// Find an engagement that authorizes `tester` on `target` right now.
    pub fn find(env: Env, tester: Address, target: String) -> Option<u64> {
        let list: Vec<u64> = env
            .storage()
            .persistent()
            .get(&DataKey::Tester(tester.clone()))
            .unwrap_or(Vec::new(&env));
        list.iter().find(|id| {
            Self::check(env.clone(), *id, tester.clone(), target.clone()) == Verdict::Authorized
        })
    }

    pub fn get(env: Env, id: u64) -> Engagement {
        load(&env, id)
    }

    pub fn engagements_of(env: Env, tester: Address) -> Vec<u64> {
        env.storage()
            .persistent()
            .get(&DataKey::Tester(tester))
            .unwrap_or(Vec::new(&env))
    }

    pub fn count(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::NextId).unwrap_or(0)
    }
}

fn verdict(env: &Env, e: &Engagement, tester: &Address, target: &String) -> Verdict {
    if e.tester != *tester {
        return Verdict::WrongTester;
    }
    if !e.scope.contains(target) {
        return Verdict::OutOfScope;
    }
    match e.status {
        Status::Proposed => return Verdict::NotAccepted,
        Status::Revoked => return Verdict::Revoked,
        Status::Reported | Status::Paid => return Verdict::Completed,
        Status::Cancelled => return Verdict::Cancelled,
        Status::Active => {}
    }
    let now = env.ledger().timestamp();
    if now < e.starts_at {
        Verdict::NotStarted
    } else if now >= e.ends_at {
        Verdict::Expired
    } else {
        Verdict::Authorized
    }
}

fn expect(env: &Env, e: &Engagement, allowed: &[Status]) {
    if !allowed.contains(&e.status) {
        panic_with_error!(env, Error::WrongStatus);
    }
}

fn pay(env: &Env, id: u64, e: &mut Engagement, auto: bool) {
    if e.payment > 0 {
        token::Client::new(env, &e.token).transfer(
            &env.current_contract_address(),
            &e.tester,
            &e.payment,
        );
    }
    e.status = Status::Paid;
    save(env, id, e);
    Paid {
        id,
        amount: e.payment,
        auto,
    }
    .publish(env);
}

fn refund(env: &Env, id: u64, e: &mut Engagement) {
    if e.payment > 0 {
        token::Client::new(env, &e.token).transfer(
            &env.current_contract_address(),
            &e.client,
            &e.payment,
        );
    }
    e.status = Status::Cancelled;
    save(env, id, e);
    Refunded {
        id,
        amount: e.payment,
    }
    .publish(env);
}

fn load(env: &Env, id: u64) -> Engagement {
    let key = DataKey::Engagement(id);
    match env.storage().persistent().get(&key) {
        Some(e) => {
            env.storage()
                .persistent()
                .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
            e
        }
        None => panic_with_error!(env, Error::NotFound),
    }
}

fn save(env: &Env, id: u64, e: &Engagement) {
    let key = DataKey::Engagement(id);
    env.storage().persistent().set(&key, e);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

#[cfg(test)]
mod test;
