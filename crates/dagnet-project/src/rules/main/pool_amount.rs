//! A declaration consumes a positive whole number of slots.
use crate::rules::constants::MAX_POOL_LIMIT;
use crate::rules::models::Problem;

pub fn pool_amount(pool: &str, value: i64) -> Result<u32, Problem> {
    let invalid = || {
        Problem::plain(format!(
            "pools.{pool} must take a whole number of slots from 1 to {MAX_POOL_LIMIT}, such as {pool} = 1"
        )).at(format!("pools.{pool}"))
    };
    if !(1..=MAX_POOL_LIMIT).contains(&value) {
        return Err(invalid());
    }
    u32::try_from(value).map_err(|_| invalid())
}
