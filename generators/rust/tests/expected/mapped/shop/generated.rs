#[path="order.u.pb.rs"]
#[allow(nonstandard_style, unused)]
pub mod shop_order_proto;
#[allow(nonstandard_style, unused)]
#[doc(inline)]
pub use shop_order_proto::*;
#[allow(nonstandard_style, unused)]
pub mod __unstable {
pub static SHOP_ORDER_DESCRIPTOR_INFO: ::protobuf::__internal::runtime::__unstable::DescriptorInfo = ::protobuf::__internal::runtime::__unstable::DescriptorInfo {
  descriptor: b"\n\x10shop/order.proto\x1a\x0fshop/item.proto\"\\\n\x05Order\x12\x18\n\x04item\x18\x01 \x01(\x0b\x32\n.shop.Item\x12\x1c\n\x06status\x18\x02 \x01(\x0e\x32\x07.StatusH\x00\x88\x01\x01\x12\x10\n\x08has_item\x18\x03 \x03(\tB\t\n\x07_status*+\n\x06Status\x12\x0f\n\x0bSTATUS_OPEN\x10\x00\x12\x10\n\x0bSTATUS_SENT\x10\xac\x02P\x00\x62\x06proto3",
  deps: &[
    &::shop-items::__unstable::SHOP_ITEM_DESCRIPTOR_INFO,
  ],
};
}
