#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    vec, Address, BytesN, Env, String,
};

const PAY: i128 = 1_000;
const START: u64 = 1_000;
const END: u64 = 1_000 + 7 * 24 * 3600;
const REVIEW: u64 = 3 * 24 * 3600;

struct T {
    env: Env,
    c: ScopeSealClient<'static>,
    token: TokenClient<'static>,
    client: Address,
    tester: Address,
}

fn setup() -> T {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 500);

    let sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    let token = TokenClient::new(&env, &sac.address());
    let client = Address::generate(&env);
    let tester = Address::generate(&env);
    StellarAssetClient::new(&env, &sac.address()).mint(&client, &10_000);

    let c = ScopeSealClient::new(&env, &env.register(ScopeSeal, ()));
    T {
        env,
        c,
        token,
        client,
        tester,
    }
}

fn s(env: &Env, v: &str) -> String {
    String::from_str(env, v)
}

fn create(t: &T) -> u64 {
    let scope = vec![
        &t.env,
        s(&t.env, "app.acme.test"),
        s(&t.env, "203.0.113.10"),
    ];
    t.c.create(
        &t.client,
        &t.tester,
        &t.token.address,
        &PAY,
        &scope,
        &BytesN::from_array(&t.env, &[7; 32]),
        &START,
        &END,
        &REVIEW,
    )
}

fn at(t: &T, ts: u64) {
    t.env.ledger().with_mut(|l| l.timestamp = ts);
}

fn check(t: &T, id: u64, target: &str) -> Verdict {
    t.c.check(&id, &t.tester, &s(&t.env, target))
}

#[test]
fn full_engagement_happy_path() {
    let t = setup();
    let id = create(&t);
    assert_eq!(t.token.balance(&t.c.address), PAY); // escrow locked

    assert_eq!(check(&t, id, "app.acme.test"), Verdict::NotAccepted);
    t.c.accept(&id);
    assert_eq!(check(&t, id, "app.acme.test"), Verdict::NotStarted);

    at(&t, START + 10);
    assert_eq!(check(&t, id, "app.acme.test"), Verdict::Authorized);
    assert_eq!(check(&t, id, "203.0.113.10"), Verdict::Authorized);
    assert_eq!(t.c.find(&t.tester, &s(&t.env, "app.acme.test")), Some(id));

    t.c.submit_report(&id, &BytesN::from_array(&t.env, &[9; 32]));
    assert_eq!(check(&t, id, "app.acme.test"), Verdict::Completed);
    t.c.approve(&id);

    assert_eq!(t.c.get(&id).status, Status::Paid);
    assert_eq!(t.token.balance(&t.tester), PAY);
    assert_eq!(t.token.balance(&t.c.address), 0);
}

#[test]
fn out_of_scope_and_wrong_tester_are_rejected() {
    let t = setup();
    let id = create(&t);
    t.c.accept(&id);
    at(&t, START + 10);
    assert_eq!(check(&t, id, "mail.acme.test"), Verdict::OutOfScope);
    let stranger = Address::generate(&t.env);
    assert_eq!(
        t.c.check(&id, &stranger, &s(&t.env, "app.acme.test")),
        Verdict::WrongTester
    );
    assert_eq!(t.c.find(&t.tester, &s(&t.env, "mail.acme.test")), None);
    assert_eq!(
        t.c.check(&99, &t.tester, &s(&t.env, "x")),
        Verdict::NotFound
    );
}

#[test]
fn authorization_expires_with_the_window() {
    let t = setup();
    let id = create(&t);
    t.c.accept(&id);
    at(&t, END);
    assert_eq!(check(&t, id, "app.acme.test"), Verdict::Expired);
}

#[test]
fn emergency_stop_revokes_immediately_and_tester_still_gets_paid_after_silence() {
    let t = setup();
    let id = create(&t);
    t.c.accept(&id);
    at(&t, START + 10);
    t.c.revoke(&id);
    assert_eq!(check(&t, id, "app.acme.test"), Verdict::Revoked);
    assert_eq!(t.c.find(&t.tester, &s(&t.env, "app.acme.test")), None);

    // Tester reports work done before the stop; client never answers.
    t.c.submit_report(&id, &BytesN::from_array(&t.env, &[1; 32]));
    let err = t.c.try_claim(&id).unwrap_err().unwrap();
    assert_eq!(err, Error::ReviewPeriodOpen.into());
    at(&t, START + 10 + REVIEW);
    t.c.claim(&id);
    assert_eq!(t.token.balance(&t.tester), PAY);
}

#[test]
fn client_can_cancel_before_acceptance() {
    let t = setup();
    let id = create(&t);
    t.c.cancel(&id);
    assert_eq!(t.token.balance(&t.client), 10_000);
    assert_eq!(check(&t, id, "app.acme.test"), Verdict::Cancelled);
    let err = t.c.try_accept(&id).unwrap_err().unwrap();
    assert_eq!(err, Error::WrongStatus.into());
}

#[test]
fn client_reclaims_if_tester_never_reports() {
    let t = setup();
    let id = create(&t);
    t.c.accept(&id);
    at(&t, END);
    let err = t.c.try_reclaim(&id).unwrap_err().unwrap();
    assert_eq!(err, Error::TooEarlyToReclaim.into());
    at(&t, END + REVIEW);
    t.c.reclaim(&id);
    assert_eq!(t.token.balance(&t.client), 10_000);
}

#[test]
fn cannot_report_before_window_or_twice_accept() {
    let t = setup();
    let id = create(&t);
    t.c.accept(&id);
    let err = t.c.try_accept(&id).unwrap_err().unwrap();
    assert_eq!(err, Error::WrongStatus.into());
    let err =
        t.c.try_submit_report(&id, &BytesN::from_array(&t.env, &[2; 32]))
            .unwrap_err()
            .unwrap();
    assert_eq!(err, Error::NotStarted.into());
}

#[test]
fn rejects_bad_engagements() {
    let t = setup();
    let hash = BytesN::from_array(&t.env, &[0; 32]);
    let scope = vec![&t.env, s(&t.env, "a")];
    let empty: soroban_sdk::Vec<String> = vec![&t.env];

    let cases = [
        (
            t.client.clone(),
            scope.clone(),
            START,
            END,
            PAY,
            Error::SameParty,
        ),
        (
            t.tester.clone(),
            empty.clone(),
            START,
            END,
            PAY,
            Error::EmptyScope,
        ),
        (
            t.tester.clone(),
            scope.clone(),
            END,
            START,
            PAY,
            Error::BadWindow,
        ),
        (
            t.tester.clone(),
            scope.clone(),
            START,
            END,
            -1,
            Error::BadAmount,
        ),
    ];
    for (tester, sc, st, en, pay, want) in cases {
        let err =
            t.c.try_create(
                &t.client,
                &tester,
                &t.token.address,
                &pay,
                &sc,
                &hash,
                &st,
                &en,
                &REVIEW,
            )
            .unwrap_err()
            .unwrap();
        assert_eq!(err, want.into());
    }
}

#[test]
fn only_the_named_parties_can_act() {
    // Without mocked auths, a stranger cannot accept or revoke.
    let t = setup();
    let id = create(&t);
    t.env.set_auths(&[]);
    assert!(t.c.try_accept(&id).is_err());
    assert!(t.c.try_revoke(&id).is_err());
    assert!(t.c.try_cancel(&id).is_err());
}
