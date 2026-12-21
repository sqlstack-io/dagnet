use crate::resources::constants::{GPU, MIB, NVIDIA_ID};
use dagnet_control::resources::constants::WHOLE;
use dagnet_control::resources::models::ResourceUnit;
use std::io::{self, Error, ErrorKind};
pub(in crate::resources) fn parse_device(
    mps_shares: Option<u32>,
    line: &str,
) -> io::Result<ResourceUnit> {
    let fields: Vec<_> = line.split(',').map(str::trim).collect();
    let [uuid, model, total, free] = fields.as_slice() else {
        return Err(Error::other("Invalid GPU inventory row"));
    };
    if !uuid.starts_with(NVIDIA_ID) || model.is_empty() {
        return Err(Error::other("Missing GPU identity"));
    }
    let shares = if cfg!(target_os = "linux") {
        mps_shares.unwrap_or(1)
    } else {
        1
    };
    Ok(ResourceUnit {
        unit_id: uuid.to_string(),
        kind: GPU.into(),
        capacity_micros: WHOLE,
        divisible: shares > 1,
        memory_bytes: mib_bytes(total)?,
        live_free_bytes: Some(mib_bytes(free)?),
        max_shares: Some(shares),
        attributes: [
            ("vendor".into(), "nvidia".into()),
            (
                "model".into(),
                model.strip_prefix("NVIDIA ").unwrap_or(model).into(),
            ),
        ]
        .into(),
    })
}
fn mib_bytes(value: &str) -> io::Result<u64> {
    value
        .parse::<u64>()
        .map_err(|e| Error::new(ErrorKind::InvalidData, e))?
        .checked_mul(MIB)
        .ok_or_else(|| Error::other("GPU memory overflow"))
}
