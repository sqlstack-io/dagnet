//! Hosts authenticate and limit wire size before calling the common decoder.

use crate::test_types::EncodingTestCase;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use dagnet_api::api::main::request_json::request_json;
use flate2::{Compression, write::GzEncoder};
use std::io::Write;

#[test]
fn given_encoded_bodies_when_decoding_then_bound_the_expansion_and_report_invalid_fields() {
    let gzip = |bytes: &[u8]| {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(bytes).expect("compress");
        encoder.finish().expect("gzip")
    };
    let body = b"[1,2]";
    let test_cases = [
        EncodingTestCase {
            description: "at limit",
            encoding: "gzip",
            bytes: gzip(body),
            limit: 5,
            expected_status: StatusCode::OK,
            expected_field: None,
        },
        EncodingTestCase {
            description: "one over",
            encoding: "gzip",
            bytes: gzip(body),
            limit: 4,
            expected_status: StatusCode::PAYLOAD_TOO_LARGE,
            expected_field: None,
        },
        EncodingTestCase {
            description: "second member",
            encoding: "gzip",
            bytes: [gzip(body), gzip(b" ")].concat(),
            limit: 5,
            expected_status: StatusCode::PAYLOAD_TOO_LARGE,
            expected_field: None,
        },
        EncodingTestCase {
            description: "wrong encoding",
            encoding: "br",
            bytes: gzip(body),
            limit: 5,
            expected_status: StatusCode::UNSUPPORTED_MEDIA_TYPE,
            expected_field: None,
        },
        EncodingTestCase {
            description: "corrupt",
            encoding: "gzip",
            bytes: body.to_vec(),
            limit: 5,
            expected_status: StatusCode::BAD_REQUEST,
            expected_field: None,
        },
        EncodingTestCase {
            description: "wrong field",
            encoding: "gzip",
            bytes: gzip(b"[1,false]"),
            limit: 10,
            expected_status: StatusCode::UNPROCESSABLE_ENTITY,
            expected_field: Some("[1]"),
        },
        EncodingTestCase {
            description: "plain wrong field",
            encoding: "identity",
            bytes: b"[1,false]".to_vec(),
            limit: 10,
            expected_status: StatusCode::UNPROCESSABLE_ENTITY,
            expected_field: Some("[1]"),
        },
    ];
    for test_case in test_cases {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        headers.insert(
            header::CONTENT_ENCODING,
            HeaderValue::from_static(test_case.encoding),
        );
        let result = request_json::<Vec<u32>>(&headers, &test_case.bytes, test_case.limit);
        let actual = result.map_or_else(
            |error| (error.status, error.field),
            |values| {
                assert_eq!(values, [1, 2]);
                (StatusCode::OK, None)
            },
        );
        assert_eq!(
            actual,
            (
                test_case.expected_status,
                test_case.expected_field.map(Into::into)
            ),
            "{}",
            test_case.description
        );
    }
}
