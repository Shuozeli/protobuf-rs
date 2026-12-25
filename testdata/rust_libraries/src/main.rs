//! Reads with each library what another one has written.

mod buffa_code {
    include!(concat!(env!("OUT_DIR"), "/buffa/mod.rs"));
}
mod prost_code {
    include!(concat!(env!("OUT_DIR"), "/prost/mod.rs"));
}
mod google_code {
    include!(concat!(env!("OUT_DIR"), "/google/generated.rs"));
}

use prost_code::shop::v1::{order::Payment, Item, Kind, Order};
use protobuf::{Parse, Serialize};

fn buffa_and_prost() {
    let order = Order {
        id: 7,
        items: vec![Item {
            name: "atlas".to_string(),
            price: 1 << 40,
            kind: Kind::Book.into(),
        }],
        stock: [("atlas".to_string(), 3)].into(),
        created: Some(prost_types::Timestamp {
            seconds: 9,
            nanos: 1,
        }),
        note: Some(String::new()),
        payment: Some(Payment::Voucher(vec![1, 2])),
        changes: vec![-1, 300],
    };
    let bytes = prost::Message::encode_to_vec(&order);

    let read: buffa_code::shop::v1::Order = buffa::Message::decode_from_slice(&bytes).unwrap();
    assert_eq!(read.id, 7);
    assert_eq!(read.items[0].name, "atlas");
    assert_eq!(read.created.seconds, 9);
    assert_eq!(read.changes, [-1, 300]);

    let written = buffa::Message::encode_to_vec(&read);
    let again: Order = prost::Message::decode(&written[..]).unwrap();
    assert_eq!(again, order);
}

fn buffa_and_google() {
    let mut inside = google_code::Parcel::new();
    inside.set_weight(2);
    let mut parcel = google_code::Parcel::new();
    parcel.set_weight(5);
    parcel.set_inside(inside);
    parcel.labels_mut().push(300);
    let bytes = parcel.serialize().unwrap();

    let read: buffa_code::shop::parcel::Parcel =
        buffa::Message::decode_from_slice(&bytes).unwrap();
    assert_eq!(read.weight, Some(5));
    assert_eq!(read.inside.weight, Some(2));
    assert_eq!(read.labels, [300]);

    let written = buffa::Message::encode_to_vec(&read);
    let again = google_code::Parcel::parse(&written).unwrap();
    assert_eq!(again.weight(), 5);
    assert_eq!(again.inside().weight(), 2);
    assert_eq!(again.labels().get(0), Some(300));
}

fn main() {
    buffa_and_prost();
    buffa_and_google();
}
