pub(crate) fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("HTTP test runtime")
        .block_on(future)
}
/// Send `GET <path>` byte for byte, so no client normalises dot segments, slashes or encodings.
pub(crate) fn raw_get(address: &str, path: &str) -> (u16, String) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(address).expect("raw socket");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .expect("raw request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("raw response");
    let (head, body) = response.split_once("\r\n\r\n").expect("HTTP head");
    let status = head
        .split(' ')
        .nth(1)
        .expect("status")
        .parse()
        .expect("numeric status");
    (status, body.to_owned())
}

/// How many assets the sources test's one file declares.
pub(crate) const SOURCE_ASSETS: usize = 2_000;

/// One file declaring `SOURCE_ASSETS` assets of three lines each: the snapshot's nodes, the sources the compile sends, and the file's size.
pub(crate) fn many_in_one_file() -> (
    std::collections::BTreeMap<String, dagnet_core::snapshot::models::PreparedNode>,
    serde_json::Value,
    usize,
) {
    let text: String = (0..SOURCE_ASSETS)
        .map(|i| format!("@asset\ndef a{i}(ctx):\n    return {i}\n"))
        .collect();
    let node = || dagnet_core::snapshot::models::PreparedNode {
        kind: "asset".into(),
        hash: String::new(),
        definition: Vec::new(),
        sources: std::collections::BTreeMap::new(),
    };
    let nodes = (0..SOURCE_ASSETS)
        .map(|i| (format!("asset:a{i}"), node()))
        .collect();
    let lines: serde_json::Map<String, serde_json::Value> = (0..SOURCE_ASSETS)
        .map(|i| {
            let first = 3 * i + 1;
            (format!("asset:a{i}"), serde_json::json!({"path": "python/nodes/many.py", "line": first, "end_line": first + 2}))
        })
        .collect();
    let size = text.len();
    (
        nodes,
        serde_json::json!({"files": {"python/nodes/many.py": text}, "nodes": lines}),
        size,
    )
}

/// `text` as it came, for a redaction that changes nothing.
pub(crate) fn unchanged(text: &str) -> String {
    text.to_owned()
}
