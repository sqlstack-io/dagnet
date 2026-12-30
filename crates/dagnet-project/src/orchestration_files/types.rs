//! A retry policy and its source, or conflicting pairs of job defaults.

pub type JobRetry<'a, T> = (&'a str, T);
pub type RetryResolution<'a, T> =
    Result<Option<(Option<&'a str>, T)>, Vec<(JobRetry<'a, T>, JobRetry<'a, T>)>>;
