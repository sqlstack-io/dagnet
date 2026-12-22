use crate::person_login::{_helpers::session::flow::exchange, models::PersonClient};

pub async fn confirm_publication(
    program: &str,
    client: &PersonClient,
    (no_browser, checkout): (bool, serde_json::Value),
    report: &impl Fn(&str),
) -> std::io::Result<String> {
    let (secret, _) = exchange(program, client, (no_browser, Some(checkout)), report).await?;
    Ok(secret)
}
