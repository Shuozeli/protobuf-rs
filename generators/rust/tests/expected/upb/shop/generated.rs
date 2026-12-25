#[path="item.u.pb.rs"]
#[allow(nonstandard_style, unused)]
pub mod shop_item_proto;
#[allow(nonstandard_style, unused)]
#[doc(inline)]
pub use shop_item_proto::*;
#[path="order.u.pb.rs"]
#[allow(nonstandard_style, unused)]
pub mod shop_order_proto;
#[allow(nonstandard_style, unused)]
#[doc(inline)]
pub use shop_order_proto::*;
#[allow(nonstandard_style, unused)]
pub mod __unstable {
pub static SHOP_ITEM_DESCRIPTOR_INFO: ::protobuf::__internal::runtime::__unstable::DescriptorInfo = ::protobuf::__internal::runtime::__unstable::DescriptorInfo {
  descriptor: b"\n\x0fshop/item.proto\x12\x04shop\"\xf3\x02\n\x04Item\x12\x14\n\x04name\x18\x01 \x01(\t:\x06\"new\"\n\x12\x1d\n\x04kind\x18\x02 \x01(\x0e\x32\x0f.shop.Item.Kind\x12\x13\n\x07picture\x18\x03 \x01(\x0c\x42\x02\x08\x01\x12$\n\x05parts\x18\x04 \x03(\x0b\x32\x15.shop.Item.PartsEntry\x12$\n\x0bother_kinds\x18\x05 \x03(\x0e\x32\x0f.shop.Item.Kind\x12\x13\n\x06weight\x18\x06 \x01(\x01:\x03inf\x12\x0e\n\x04\x63ode\x18\x07 \x01(\x03H\x00\x12\x19\n\x03set\x18\x08 \x01(\x0b\x32\n.shop.ItemH\x00\x1a\x38\n\nPartsEntry\x12\x0b\n\x03key\x18\x01 \x01(\t\x12\x19\n\x05value\x18\x02 \x01(\x0b\x32\n.shop.Item:\x02\x38\x01\"S\n\x04Kind\x12\x10\n\x0cKIND_UNKNOWN\x10\x00\x12\x0c\n\x08KIND_TOY\x10\x01\x12\r\n\tKIND_GAME\x10\x01\x12\x14\n\x07KIND_2D\x10\xfe\xff\xff\xff\xff\xff\xff\xff\xff\x01\x1a\x06\x10\x01:\x02\x10\x02\x42\x06\n\x04typeb\x08\x65\x64itionsp\xe8\x07",
  deps: &[
  ],
};
pub static SHOP_ORDER_DESCRIPTOR_INFO: ::protobuf::__internal::runtime::__unstable::DescriptorInfo = ::protobuf::__internal::runtime::__unstable::DescriptorInfo {
  descriptor: b"\n\x10shop/order.proto\x1a\x0fshop/item.proto\"\\\n\x05Order\x12\x18\n\x04item\x18\x01 \x01(\x0b\x32\n.shop.Item\x12\x1c\n\x06status\x18\x02 \x01(\x0e\x32\x07.StatusH\x00\x88\x01\x01\x12\x10\n\x08has_item\x18\x03 \x03(\tB\t\n\x07_status*+\n\x06Status\x12\x0f\n\x0bSTATUS_OPEN\x10\x00\x12\x10\n\x0bSTATUS_SENT\x10\xac\x02P\x00\x62\x06proto3",
  deps: &[
    &super::__unstable::SHOP_ITEM_DESCRIPTOR_INFO,
  ],
};
}
