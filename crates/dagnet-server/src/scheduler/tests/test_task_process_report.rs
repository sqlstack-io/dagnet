use std::io::{Read, Seek, SeekFrom, Write};

use crate::scheduler::_helpers::asset::live_report::report_file;
use crate::scheduler::tests::test_types::TaskProcessReportTestCase;

/// The most of the report the server reads in one poll.
const ONE_POLL: u64 = 256 * 1024;

#[test]
fn given_a_task_process_writing_its_report_when_the_server_reads_part_of_it_then_the_next_write_still_lands_at_the_end()
 {
    let test_cases = [
        TaskProcessReportTestCase {
            description: "a backlog shorter than one read",
            backlog: 1_000,
            expected_len: 1_000 + 5,
        },
        TaskProcessReportTestCase {
            description: "a backlog longer than one read",
            backlog: 300 * 1024,
            expected_len: 300 * 1024 + 5,
        },
    ];
    for test_case in test_cases {
        let mut server = report_file().expect("report");
        let mut child = server.try_clone().expect("child's handle");
        child
            .write_all(&vec![b'x'; test_case.backlog])
            .expect("backlog");
        let mut read: Vec<u8> = Vec::new();
        server.seek(SeekFrom::Start(0)).expect("seek");
        (&mut server)
            .take(ONE_POLL)
            .read_to_end(&mut read)
            .expect("one poll");
        child.write_all(b"tail\n").expect("next line");
        let mut whole: Vec<u8> = Vec::new();
        server.seek(SeekFrom::Start(0)).expect("rewind");
        server.read_to_end(&mut whole).expect("whole report");
        assert_eq!(
            (whole.len(), whole.get(test_case.backlog..)),
            (test_case.expected_len, Some(&b"tail\n"[..])),
            "{}",
            test_case.description
        );
    }
}
