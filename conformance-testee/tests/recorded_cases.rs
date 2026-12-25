//! Runs the requests that `run.sh` recorded from the official conformance
//! tests, so that they are also checked where the official runner is not there.

use protoc_rs_conformance_testee::conformance::{
    conformance_response::Result as Answer, ConformanceRequest, ConformanceResponse,
};
use protoc_rs_conformance_testee::testee::{read_message, Testee};
use protoc_rs_runtime::decode;

const CASES: &[u8] = include_bytes!("../../testdata/conformance/cases.bin");

/// Without the texts of errors, which may change.
fn comparable(answer: Answer) -> Answer {
    match answer {
        Answer::ParseError(_) => Answer::ParseError(String::new()),
        Answer::SerializeError(_) => Answer::SerializeError(String::new()),
        Answer::Skipped(_) => Answer::Skipped(String::new()),
        answer => answer,
    }
}

#[test]
fn answers_are_as_recorded() {
    // Arrange
    let testee = Testee::new();
    let mut cases = CASES;
    let mut recorded = Vec::new();
    while let Some(request) = read_message(&mut cases).unwrap() {
        let response = read_message(&mut cases).unwrap().unwrap();
        let request: ConformanceRequest = decode(&request).unwrap();
        let response: ConformanceResponse = decode(&response).unwrap();
        recorded.push((request, response.result.unwrap()));
    }

    // Act
    let answers: Vec<Answer> = recorded
        .iter()
        .map(|(request, _)| testee.answer(request))
        .collect();

    // Assert
    assert!(recorded.len() > 5000, "only {} cases", recorded.len());
    for ((request, expected), answer) in recorded.into_iter().zip(answers) {
        assert_eq!(comparable(answer), comparable(expected), "{request:?}");
    }
}
