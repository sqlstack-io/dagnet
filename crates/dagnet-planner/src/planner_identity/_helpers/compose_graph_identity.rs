//! A node identity composed from its local hash and the hashes of its available upstreams.

use dagnet_core::digest::main::sha256_hex::sha256_hex;

/// The hash of the local hash and each upstream hash, one per line.
pub(crate) fn compose_graph_identity(local_hash: &str, upstream_hashes: &[&str]) -> String {
    let mut text: String = local_hash.to_owned();
    for upstream_hash in upstream_hashes {
        text.push('\n');
        text.push_str(upstream_hash);
    }
    sha256_hex(text.as_bytes())
}
