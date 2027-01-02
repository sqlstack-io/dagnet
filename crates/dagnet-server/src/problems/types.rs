use std::collections::BTreeSet;
use std::future::Future;

use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::declarations::types::PublishedReadHost;
use crate::location_health::models::Observation;
use crate::location_health::types::{HealthFact, LocationReport};
use crate::problems::models::LiveTarget;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

pub(crate) type RecentReports<R> = (chrono::NaiveDate, Vec<Observation<R>>);

/// The host's reports, states and facts, and the problems only it can find.
pub trait ProblemHost: PublishedReadHost + Send + Sync + 'static {
    type Report: LocationReport;
    /// A target's state, as the host works it out from its reports.
    type State: Copy
        + PartialEq
        + Serialize
        + utoipa::ToSchema
        + std::fmt::Debug
        + Send
        + Sync
        + 'static;
    type Fact: HealthFact;
    /// The host's own problems, listed beside the server's.
    type Problems: HostProblems<Self::Fact>;
    /// What the host shows of one target beside its state.
    type Health: Serialize + utoipa::ToSchema + Send;
    /// `target`'s state at `now` from its newest observations.
    fn state(observations: &[Observation<Self::Report>], at: (&str, DateTime<Utc>)) -> Self::State;
    /// The fact `state` is; `published` tells a target with a version to run from one without.
    fn fact_of(state: Self::State, published: bool) -> Self::Fact;
    /// When the failure that decided `state` was reported and its text; `None` for a state that isn't a failure.
    fn failure(
        observations: &[Observation<Self::Report>],
        state: Self::State,
    ) -> Option<(DateTime<Utc>, Option<String>)>;
    /// Observations the server works out itself for `scope`, beside those the location reported.
    fn derived_observations(
        transaction: ControlTransaction,
        scope: (Uuid, &str),
    ) -> impl Future<Output = Result<Observed<Self::Report>, ControlError>> + Send;
    /// The host's problems of `scope`'s target, or every target's given the live ones.
    fn problems(
        &self,
        transaction: ControlTransaction,
        scope: ProblemScope<'_, Self::Report>,
    ) -> impl Future<Output = Result<(ControlTransaction, Self::Problems), ControlError>> + Send;
    /// What the host shows of `scope`'s target given its observations and when its current snapshot was published, with the facts that open.
    fn target_health(
        &self,
        transaction: ControlTransaction,
        target: TargetReading<'_, Self::Report>,
    ) -> impl Future<Output = Result<HostHealth<Self>, ControlError>> + Send;
}

/// One target's scope, newest observations and current publication time, as a host reads its health.
pub type TargetReading<'a, R> = ((Uuid, &'a str), &'a [Observation<R>], Option<DateTime<Utc>>);

/// A host's own problems: the targets they name, kept for those a person may see, and their facts.
pub trait HostProblems<F>: Serialize + utoipa::ToSchema + Default + Send {
    fn targets(&self) -> BTreeSet<(Uuid, String)>;
    fn retain(&mut self, listed: &BTreeSet<(Uuid, String)>);
    fn facts(&self) -> Vec<F>;
}

/// Observations read inside a transaction.
pub type Observed<R> = (ControlTransaction, Vec<Observation<R>>);

/// One target's scope, or every target's with the live ones.
pub type ProblemScope<'a, R> = (Option<(Uuid, &'a str)>, &'a [LiveTarget<R>]);

/// What a host shows of a target, with the facts that open.
pub type HostHealth<H> = (
    ControlTransaction,
    (<H as ProblemHost>::Health, Vec<<H as ProblemHost>::Fact>),
);

/// Live targets failing, then every live target.
pub type LiveFailures<H> = (
    Vec<crate::problems::models::FailingLocation<<H as ProblemHost>::State>>,
    Vec<LiveTarget<<H as ProblemHost>::Report>>,
);

/// The person reads of one target's health, by its host.
pub type TargetHealth<H> = crate::problems::models::PersonLocationHealth<
    <H as ProblemHost>::State,
    <H as ProblemHost>::Fact,
    <H as ProblemHost>::Health,
    <H as ProblemHost>::Report,
    <<H as ProblemHost>::Report as LocationReport>::DeployExtra,
>;
