import datetime

from google.protobuf import any_pb2 as _any_pb2
from google.protobuf import cpp_features_pb2 as _cpp_features_pb2
from google.protobuf import descriptor_pb2 as _descriptor_pb2
from google.protobuf import duration_pb2 as _duration_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
import importlib
_all_pb2 = importlib.import_module('shop.import.all_pb2')
from shop import types_v1_pb2 as _types_v1_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf.internal import python_message as _python_message
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from google.protobuf import service as _service
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import Any as _Any, ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class Status(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    UNKNOWN: _ClassVar[Status]
    OPEN: _ClassVar[Status]
    STARTED: _ClassVar[Status]
UNKNOWN: Status
OPEN: Status
STARTED: Status
LABEL_FIELD_NUMBER: int
label: _descriptor.FieldDescriptor
ONLY_IN_SOURCE_FIELD_NUMBER: int
only_in_source: _descriptor.FieldDescriptor
CODE_FIELD_NUMBER: int
code: _descriptor.FieldDescriptor
WEIGHT_FIELD_NUMBER: int
weight: _descriptor.FieldDescriptor
IS_SLOW_FIELD_NUMBER: int
is_slow: _descriptor.FieldDescriptor

class Order(_message.Message):
    __slots__ = ("self", "self_", "data", "color", "kinds", "weights", "items", "kind_by_number", "times", "delay", "details", "cash", "voucher", "line")
    Extensions: _python_message._ExtensionDict
    class Kind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
        __slots__ = ()
        SMALL: _ClassVar[Order.Kind]
        LARGE: _ClassVar[Order.Kind]
    SMALL: Order.Kind
    LARGE: Order.Kind
    class Item(_message.Message):
        __slots__ = ("order", "prices")
        class Order(_message.Message):
            __slots__ = ()
            def __init__(self) -> None: ...
        ORDER_FIELD_NUMBER: _ClassVar[int]
        PRICES_FIELD_NUMBER: _ClassVar[int]
        order: Order.Item.Order
        prices: _containers.RepeatedCompositeFieldContainer[_types_v1_pb2.Money]
        def __init__(self, order: _Optional[_Union[Order.Item.Order, _Mapping[_Any, _Any]]] = ..., prices: _Optional[_Iterable[_Union[_types_v1_pb2.Money, _Mapping[_Any, _Any]]]] = ...) -> None: ...
    class Status(_message.Message):
        __slots__ = ()
        def __init__(self) -> None: ...
    class ItemsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: Order.Item
        def __init__(self, key: _Optional[str] = ..., value: _Optional[_Union[Order.Item, _Mapping[_Any, _Any]]] = ...) -> None: ...
    class KindByNumberEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: int
        value: Order.Kind
        def __init__(self, key: _Optional[int] = ..., value: _Optional[_Union[Order.Kind, str]] = ...) -> None: ...
    class TimesEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: bool
        value: _timestamp_pb2.Timestamp
        def __init__(self, key: _Optional[bool] = ..., value: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping[_Any, _Any]]] = ...) -> None: ...
    class Line(_message.Message):
        __slots__ = ("is_free",)
        IS_FREE_FIELD_NUMBER: _ClassVar[int]
        is_free: bool
        def __init__(self, is_free: _Optional[bool] = ...) -> None: ...
    ORDER_FIELD_NUMBER: _ClassVar[int]
    order: _descriptor.FieldDescriptor
    SELF_FIELD_NUMBER: _ClassVar[int]
    SELF__FIELD_NUMBER: _ClassVar[int]
    FROM_FIELD_NUMBER: _ClassVar[int]
    DATA_FIELD_NUMBER: _ClassVar[int]
    COLOR_FIELD_NUMBER: _ClassVar[int]
    KINDS_FIELD_NUMBER: _ClassVar[int]
    WEIGHTS_FIELD_NUMBER: _ClassVar[int]
    ITEMS_FIELD_NUMBER: _ClassVar[int]
    KIND_BY_NUMBER_FIELD_NUMBER: _ClassVar[int]
    TIMES_FIELD_NUMBER: _ClassVar[int]
    DELAY_FIELD_NUMBER: _ClassVar[int]
    DETAILS_FIELD_NUMBER: _ClassVar[int]
    CASH_FIELD_NUMBER: _ClassVar[int]
    VOUCHER_FIELD_NUMBER: _ClassVar[int]
    LINE_FIELD_NUMBER: _ClassVar[int]
    self: str
    self_: str
    data: bytes
    color: _types_v1_pb2.Color
    kinds: _containers.RepeatedScalarFieldContainer[Order.Kind]
    weights: _containers.RepeatedScalarFieldContainer[float]
    items: _containers.MessageMap[str, Order.Item]
    kind_by_number: _containers.ScalarMap[int, Order.Kind]
    times: _containers.MessageMap[bool, _timestamp_pb2.Timestamp]
    delay: _duration_pb2.Duration
    details: _containers.RepeatedCompositeFieldContainer[_any_pb2.Any]
    cash: float
    voucher: Order.Item
    line: _containers.RepeatedCompositeFieldContainer[Order.Line]
    def __init__(self__, self: _Optional[str] = ..., self_: _Optional[str] = ..., data: _Optional[bytes] = ..., color: _Optional[_Union[_types_v1_pb2.Color, str]] = ..., kinds: _Optional[_Iterable[_Union[Order.Kind, str]]] = ..., weights: _Optional[_Iterable[float]] = ..., items: _Optional[_Mapping[str, Order.Item]] = ..., kind_by_number: _Optional[_Mapping[int, Order.Kind]] = ..., times: _Optional[_Mapping[bool, _timestamp_pb2.Timestamp]] = ..., delay: _Optional[_Union[datetime.timedelta, _duration_pb2.Duration, _Mapping[_Any, _Any]]] = ..., details: _Optional[_Iterable[_Union[_any_pb2.Any, _Mapping[_Any, _Any]]]] = ..., cash: _Optional[float] = ..., voucher: _Optional[_Union[Order.Item, _Mapping[_Any, _Any]]] = ..., line: _Optional[_Iterable[_Union[Order.Line, _Mapping[_Any, _Any]]]] = ..., **kwargs) -> None: ...

class Single(_message.Message):
    __slots__ = ("value",)
    VALUE_FIELD_NUMBER: _ClassVar[int]
    value: int
    def __init__(self, value: _Optional[int] = ...) -> None: ...

class Orders(_service.service): ...

class Orders_Stub(Orders): ...
